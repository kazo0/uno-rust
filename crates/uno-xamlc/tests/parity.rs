//! One compile job with theme selection and code-behind both on, as the CLI runs it. Each page
//! is loaded through the runtime loader and the compiled build, and the results are compared.
#[path = "fixtures/parity/CallPage.xaml.rs"]
mod code;
pub use code::CallPageCode;
#[path = "fixtures/parity/EventOrder.xaml.rs"]
mod event_order;
#[path = "generated/parity/mod.rs"]
mod generated;

use std::{rc::Rc, sync::Arc};
use uno_base::Strong;
use uno_binding::{ValueConverter, ValueConverterObject};
use uno_element::{
    BitmapIcon, BitmapIconSource, DataTemplate, FrameworkElement, Panel, UIElementCollection,
    VisualTreeHelper, activate_type, buttons::HyperlinkButton,
};
use uno_imaging::BitmapImage;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex, property_by_name, type_info},
    tables::*,
};
use uno_props::{
    DependencyObject, SolidColorBrush, Theme, Value,
    diagnostics::{self, DiagnosticKind},
};
use uno_styling::{
    Application, ResourceDictionary, Setter, SetterBaseCollection, Style,
    framework_theming::{FixedSystemSettings, install_system_settings},
    resource_resolver::set_custom_resource_loader,
};
use uno_types::Color;
use uno_xaml::{ParseOptions, XamlReader};

type Element = Strong<DependencyObject>;

const STRINGS: &str = r#"<root>
  <data name="Greeting"><value>Hi</value></data>
  <data name="Width"><value>120</value></data>
  <data name="Logo"><value>Assets/logo.png</value></data>
  <data name="Hint.[using:Microsoft.UI.Xaml.Controls]ToolTipService.ToolTip"><value>From x:Uid</value></data>
  <data name="OtherHint.[using:Microsoft.UI.Xaml.Controls]ToolTipService.ToolTip"><value>Replaced by x:Uid</value></data>
</root>"#;

struct Upper;

impl ValueConverter for Upper {
    fn convert(
        &self,
        value: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        Ok(match value {
            Value::Str(text) => Some(Value::Str(text.to_uppercase().into())),
            _ => None,
        })
    }

    fn convert_back(
        &self,
        value: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        Ok(Some(value.clone()))
    }
}

/// Reads the page of fixture `file` in both builds and returns the loader's result, after
/// checking that the compiled one is equal. The registries and resources are thread-local.
fn both<T: PartialEq + std::fmt::Debug + Send + 'static>(
    file: &'static str,
    page: fn() -> Element,
    read: fn(&Element) -> T,
) -> T {
    let run = move |compiled: bool| {
        std::thread::spawn(move || {
            install_system_settings(Arc::new(FixedSystemSettings::light()));
            uno_imaging::install_package_provider(std::ptr::null_mut(), |_, path| {
                (path.as_str() == "Strings/Resources.resw").then_some(STRINGS)
            });
            diagnostics::set_strict(true);
            set_custom_resource_loader(Some(|key, _, _| {
                Some(match key {
                    "Upper" => Value::Object(ValueConverterObject::wrap(Rc::new(Upper))),
                    "Width" => Value::Str("50".into()),
                    _ => panic!("unexpected key {key}"),
                })
            }));
            let theme = if compiled {
                generated::theme::install()
            } else {
                uno_theme_fluent::install().unwrap()
            };
            ResourceDictionary::merge(&Application::resources(), &theme).unwrap();
            read(&if compiled {
                generated::register_all();
                page()
            } else {
                let path = format!(
                    "{}/tests/fixtures/parity/{file}",
                    env!("CARGO_MANIFEST_DIR")
                );
                let text = std::fs::read_to_string(path).unwrap();
                XamlReader::load_with_options(&text, None, &ParseOptions::untrusted()).unwrap()
            })
        })
        .join()
        .unwrap()
    };
    let loader = run(false);
    assert_eq!(
        run(true),
        loader,
        "{file}: compiled differs from the loader"
    );
    loader
}

fn named(page: &Element, name: &str) -> Element {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("no {name}"))
}

/// A property value in a form that two threads can compare.
fn show(obj: &Element, property: &str) -> String {
    match obj.get_value(property_by_name(obj.type_index(), property).unwrap()) {
        Value::Object(value) => match SolidColorBrush::color(&value) {
            Some(color) => format!("{color:?}"),
            None => type_info(value.type_index()).unwrap().name().to_owned(),
        },
        value => format!("{value:?}"),
    }
}

fn resource(page: &Element, key: &str) -> Element {
    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
    else {
        panic!("no resources")
    };
    match ResourceDictionary::lookup(&resources, &key.into(), Theme::Light, false) {
        Some(Value::Object(value)) => value,
        other => panic!("{key}: {other:?}"),
    }
}

fn child(panel: &Element, index: u32) -> Element {
    match UIElementCollection::get_at(&Panel::children(panel).unwrap(), index) {
        Ok(Value::Object(child)) => child,
        other => panic!("child {index}: {other:?}"),
    }
}

/// Bindings start when their target enters the tree.
fn enter(obj: &Element) {
    uno_props::expression::on_enter_all(obj);
}

#[test]
fn tracer_binding_elements_match_the_loader() {
    let shown = both(
        "BindingElement.xaml",
        || activate_type(generated::binding_element::register()).unwrap(),
        |page| {
            let mut shown = Vec::new();
            let mut add = |name: &str, value: String| shown.push(format!("{name}={value}"));
            let targets = [
                ("Typed", "Text"),
                ("Converted", "Text"),
                ("Fallback", "Text"),
                ("TwoWay", "Text"),
                ("Tagged", "Tag"),
                ("Content", "Content"),
                ("Implicit", "Content"),
            ];
            for (name, _) in targets {
                enter(&named(page, name));
            }
            let text = PropertyIndex(PROP_TEXTBLOCK_TEXT);
            // The last step writes through the TwoWay target.
            for (changed, value) in [("Source", "one"), ("TwoWay", "two")] {
                named(page, changed)
                    .set_value(text, Value::Str(value.into()))
                    .unwrap();
                for (name, property) in targets {
                    add(name, show(&named(page, name), property));
                }
            }
            add("Source", show(&named(page, "Source"), "Text"));

            let setters = Style::setters(&resource(page, "TagStyle"));
            let Value::Object(value) =
                Setter::value(&SetterBaseCollection::get_at(&setters, 0).unwrap())
            else {
                panic!("Setter.Value is not an object")
            };
            add("Setter", show(&value, "Path"));

            let entry = resource(page, "Entry");
            enter(&entry);
            add("Entry", show(&entry, "Tag"));

            let root = DataTemplate::load_content(&resource(page, "Template")).unwrap();
            root.set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
                Value::Str("item".into()),
            )
            .unwrap();
            for index in 0..2 {
                enter(&child(&root, index));
                add("Template", show(&child(&root, index), "Text"));
            }
            shown
        },
    );
    assert_eq!(
        shown,
        [
            "Typed=Str(\"one\")",
            "Converted=Str(\"ONE\")",
            "Fallback=Str(\"fallback\")",
            "TwoWay=Str(\"one\")",
            "Tagged=Str(\"one\")",
            "Content=Str(\"one\")",
            "Implicit=Str(\"one\")",
            "Typed=Str(\"two\")",
            "Converted=Str(\"TWO\")",
            "Fallback=Str(\"fallback\")",
            "TwoWay=Str(\"two\")",
            "Tagged=Str(\"two\")",
            "Content=Str(\"two\")",
            "Implicit=Str(\"two\")",
            "Source=Str(\"two\")",
            "Setter=Str(\"Text\")",
            "Entry=Str(\"entry fallback\")",
            "Template=Str(\"ITEM\")",
            "Template=Str(\"template fallback\")",
        ]
    );
}

/// The text of every TextBlock in a panel.
fn texts(panel: &Element) -> Vec<String> {
    let children = Panel::children(panel).unwrap();
    (0..UIElementCollection::size(&children))
        .map(|index| show(&child(panel, index), "Text"))
        .collect()
}

/// The colours of the gradient that is the background of `border`.
fn stops(border: &Element) -> Vec<String> {
    let Value::Object(brush) = border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) else {
        panic!("no background")
    };
    let stops = uno_element::GradientBrush::gradient_stops(&brush).unwrap();
    uno_element::GradientStopCollection::items(&stops)
        .iter()
        .map(|stop| show(stop, "Color"))
        .collect()
}

#[test]
fn static_resources_in_collections_match_the_loader() {
    let shown = both(
        "CollectionItems.xaml",
        || activate_type(generated::collection_items::register()).unwrap(),
        |page| {
            let template = DataTemplate::load_content(&resource(page, "Template")).unwrap();
            [
                texts(&named(page, "Items")),
                texts(&named(page, "Themed")),
                texts(&resource(page, "Entry")),
                texts(&template),
                stops(&named(page, "Stops")),
                stops(&named(page, "Collection")),
            ]
        },
    );
    let color = |r, b| {
        let color = uno_props::StructValue::Color(Color { a: 255, r, g: 0, b });
        format!("{:?}", Value::Struct(color))
    };
    let three = ["first", "shared", "last"].map(|text| format!("Str({text:?})"));
    let two = [&three[0], &three[2]].map(String::clone);
    let gradient = vec![color(255, 0), color(0, 255)];
    assert_eq!(
        shown,
        [
            three.to_vec(),
            two.to_vec(),
            three.to_vec(),
            three.to_vec(),
            gradient.clone(),
            gradient,
        ]
    );
}

/// The elements below `element`, one on each line.
fn tree(element: &Element, depth: usize, out: &mut String) {
    let info = type_info(element.type_index()).unwrap();
    let name = info.name().rsplit('.').next().unwrap();
    out.push_str(&format!("{:depth$}{name}", ""));
    if element.type_index().0 == TYPE_TEXTBLOCK {
        out.push_str(&format!(" {}", show(element, "Text")));
    }
    out.push('\n');
    for index in 0..VisualTreeHelper::get_children_count(element) {
        let child = VisualTreeHelper::get_child(element, index as i32).unwrap();
        tree(&child, depth + 1, out);
    }
}

#[test]
fn an_items_control_matches_the_loader() {
    let shown = both(
        "PlainItemsControl.xaml",
        || activate_type(generated::plain_items_control::register()).unwrap(),
        |page| {
            extern "C" fn noop(_: *mut std::ffi::c_void) {}
            let _queue =
                uno_dispatch::DispatcherQueue::create_on_current_thread(uno_host::HostCallbacks {
                    ctx: std::ptr::null_mut(),
                    wake: noop,
                    request_frame: noop,
                });
            let root = Rc::new(uno_element::ContentRoot::new());
            root.set_size(uno_types::SizeF {
                width: 200.0,
                height: 100.0,
            });
            root.set_root_visual(Some(page.clone())).unwrap();
            uno_element::update_layout(&root).unwrap();
            let Value::Object(panel) = uno_element::UserControl::content(page) else {
                panic!("no content")
            };
            let mut shown = String::new();
            tree(&panel, 0, &mut shown);
            shown
        },
    );
    for text in ["first", "second", "inner"] {
        assert!(shown.contains(&format!("TextBlock Str({text:?})")), "{shown}");
    }
    assert_eq!(shown.matches("ItemsPresenter\n").count(), 2, "{shown}");
}

/// A window of 600x600 with its RGBA pixels, which no assertion prints.
#[derive(PartialEq)]
struct Frame(Vec<u8>);

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a frame of {} bytes", self.0.len())
    }
}

impl Frame {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let at = (y * 600 + x) * 4;
        self.0[at..at + 4].try_into().unwrap()
    }
}

/// Left, top, width and height in the window.
fn box_of(element: &Element) -> [f64; 4] {
    let at = uno_element::UIElement::transform_to_visual(element, None);
    let size = uno_element::UIElement::render_size(element);
    [at.offset_x, at.offset_y, size.width.into(), size.height.into()]
}

fn type_name(value: &Value) -> String {
    match value {
        Value::Object(object) => {
            let info = type_info(object.type_index()).unwrap();
            info.name().rsplit('.').next().unwrap().to_owned()
        }
        value => format!("{value:?}"),
    }
}

/// The type and the name of every element below `element`, in tree order.
fn descendants(element: &Element) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for index in 0..VisualTreeHelper::get_children_count(element) {
        let child = VisualTreeHelper::get_child(element, index as i32).unwrap();
        let name = child.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME));
        found.push((type_name(&Value::Object(child.clone())), type_name(&name)));
        found.extend(descendants(&child));
    }
    found
}

/// XAML whose content property or collection the loader could not fill before quick task
/// 261227-vgf. [`content_and_collections_compile`] has more forms.
#[test]
fn content_and_collections_match_the_loader() {
    use uno_element::{
        ContentControl, Control, DependencyObjectCollection, commands::CommandBar,
        composition_target, repeater::ItemsRepeater,
    };
    let (content, commands, add, items, parent, template, frame) = both(
        "ContentCollections.xaml",
        || activate_type(generated::content_collections::register()).unwrap(),
        |page| {
            use uno_gfx::DrawingFactory;
            extern "C" fn noop(_: *mut std::ffi::c_void) {}
            let queue =
                uno_dispatch::DispatcherQueue::create_on_current_thread(uno_host::HostCallbacks {
                    ctx: std::ptr::null_mut(),
                    wake: noop,
                    request_frame: noop,
                });
            let root = Rc::new(uno_element::ContentRoot::new());
            root.set_size(uno_types::SizeF {
                width: 600.0,
                height: 600.0,
            });
            root.set_root_visual(Some(page.clone())).unwrap();
            // 20 frames, so that the transitions of the templates have ended.
            for now in (0..20).map(|frame| frame * 16_000_000) {
                queue.pump(now).unwrap();
                composition_target::prepare_frame(&root, now).unwrap();
            }
            let factory = uno_gfx_skia::SkiaDrawingFactory::load_default().unwrap();
            let snapshot = composition_target::frame(&root, &factory, 320_000_000).unwrap();
            let mut target = factory.create_software_target(600, 600).unwrap();
            uno_composition::frame_snapshot::replay(&snapshot, target.session());

            let bar = named(page, "Bar");
            let commands = CommandBar::primary_commands(&bar);
            let commands: Vec<_> = (0..DependencyObjectCollection::size(&commands))
                .map(|i| type_name(&DependencyObjectCollection::get_at(&commands, i).unwrap()))
                .collect();
            // The containers of the children. The parts of the templates are compared below.
            let host = Control::get_template_child(
                &named(page, "Parent"),
                "NavigationViewItemMenuItemsHost",
            );
            let items: Vec<_> = (0..)
                .map_while(|i| ItemsRepeater::try_get_element(host.as_ref().unwrap(), i))
                .map(|item| {
                    let content = type_name(&ContentControl::content(&item));
                    (type_name(&Value::Object(item.clone())), content, box_of(&item))
                })
                .collect();
            (
                type_name(&ContentControl::content(&bar)),
                commands,
                box_of(&named(page, "Add")),
                items,
                box_of(&named(page, "Parent")),
                descendants(&named(page, "Parent")),
                Frame(target.read_pixels()),
            )
        },
    );
    for part in ["ExpandCollapseChevron", "ExpandCollapseChevronIcon", "InfoBadgePresenter"] {
        let name = format!("Str({part:?})");
        assert!(template.iter().any(|(_, other)| *other == name), "no {part} in {template:?}");
    }
    assert_eq!(content, "TextBlock");
    assert_eq!(commands, ["AppBarButton", "AppBarSeparator", "AppBarToggleButton"]);
    let [x, y, width, height] = add;
    assert!(width > 20.0 && height > 20.0, "{add:?}");
    let middle = frame.at((x + width / 2.0) as usize, y as usize + 8);
    assert_eq!(middle, [255, 0, 0, 255], "the background of the button at {add:?}");

    let (red, blue, nothing) = ([255, 0, 0, 255], [0, 0, 255, 255], [0; 4]);
    // The tolerance is that of the radial gradient in brushes.rs of uno-element.
    let close = |x, y, expected: [u8; 4]| {
        let pixel = frame.at(x, y);
        assert!(pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 6), "{x},{y}: {pixel:?}");
    };
    for left in [0, 500] {
        close(left + 50, 150, red);
        close(left + 99, 150, blue);
        close(left + 50, 100, blue);
    }
    for left in [100, 200, 300] {
        assert_eq!(frame.at(left + 25, 125), red, "inside the triangle at {left}");
        assert_eq!(frame.at(left + 75, 175), nothing, "outside the triangle at {left}");
    }
    assert_eq!(frame.at(410, 110), red, "the outer shape");
    assert_eq!(frame.at(450, 150), nothing, "the hole");

    let names: Vec<_> = items.iter().map(|(name, content, _)| (&name[..], &content[..])).collect();
    assert_eq!(
        names,
        [
            ("NavigationViewItem", "Str(\"Child\")"),
            ("NavigationViewItemSeparator", "Null"),
            ("NavigationViewItemHeader", "Str(\"Header\")"),
        ]
    );
    // One below the other, under the row of the parent and inside it.
    let mut top = parent[1] + 30.0;
    for (name, _, at) in &items {
        assert!(at[1] >= top && at[2] > 0.0 && at[3] > 0.0, "{name}: {at:?} below {top}");
        top = at[1] + at[3];
    }
    assert!(top <= parent[1] + parent[3], "{items:?} in {parent:?}");
}

/// The string forms of PointCollection and DoubleCollection, one Polygon for each, and those of
/// the definitions of a Grid (Uno When_Grid_Uses_New_Succinct_Syntax.xamltest).
#[test]
fn string_collections_match_the_loader() {
    use uno_element::{
        GeometryCollections, Grid,
        grid_definitions::{
            ColumnDefinition, ColumnDefinitionCollection, RowDefinition, RowDefinitionCollection,
        },
    };
    use uno_types::{GridLength, GridUnitType};
    let (shapes, rows, columns, errors) = both(
        "StringCollections.xaml",
        || activate_type(generated::string_collections::register()).unwrap(),
        |page| {
            let items = |shape: &Element, property| match shape.get_value(PropertyIndex(property)) {
                Value::Object(collection) => GeometryCollections::items(&collection)
                    .iter()
                    .map(|item| match item {
                        Value::Struct(uno_props::StructValue::Point(point)) => format!("{},{}", point.x, point.y),
                        Value::F64(value) => value.to_string(),
                        other => panic!("{other:?}"),
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                other => panic!("no collection: {other:?}"),
            };
            let panel = named(page, "Shapes");
            let count = UIElementCollection::size(&Panel::children(&panel).unwrap());
            let shapes: Vec<_> = (0..count)
                .map(|index| child(&panel, index))
                .map(|shape| (items(&shape, PROP_POLYGON_POINTS), items(&shape, PROP_SHAPE_STROKEDASHARRAY)))
                .collect();
            // The loader records the unported types of the theme as well.
            let errors: Vec<_> = uno_xaml::take_deferred_errors()
                .iter()
                .map(|error| error.to_string())
                .filter(|error| !error.starts_with("ms-appx:///Microsoft.UI.Xaml/Themes/"))
                .collect();
            let grid = named(page, "Cells");
            let (rows, columns) = (Grid::row_definitions(&grid), Grid::column_definitions(&grid));
            let rows: Vec<_> = (0..)
                .map_while(|index| RowDefinitionCollection::get(&rows, index))
                .map(|row| RowDefinition::height(&row))
                .collect();
            let columns: Vec<_> = (0..)
                .map_while(|index| ColumnDefinitionCollection::get(&columns, index))
                .map(|column| ColumnDefinition::width(&column))
                .collect();
            (shapes, rows, columns, errors)
        },
    );
    assert_eq!(errors, Vec::<String>::new());
    assert_eq!(shapes, vec![("0,0 100,0 0,100".to_owned(), "2 1".to_owned()); 7]);
    let star = |value| GridLength { value, unit: GridUnitType::Star };
    let pixel = |value| GridLength { value, unit: GridUnitType::Pixel };
    assert_eq!(rows, [star(1.0), GridLength::AUTO, pixel(25.0), pixel(14.0), pixel(20.0)]);
    assert_eq!(columns, [star(1.0), star(2.0), GridLength::AUTO, star(1.0), pixel(300.0)]);
}

const XMLNS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

/// Line, column and message of an error. The two builds name the file differently.
fn located(error: &uno_xaml::XamlError) -> (u32, u32, String) {
    let at = error.position();
    (at.line, at.column, error.message().to_owned())
}

fn in_memory_job() -> uno_xamlc::Job {
    uno_xamlc::Job {
        xaml_dir: "in-memory".into(),
        out_dir: "in-memory".into(),
        profile: Default::default(),
        code_behind_dir: None,
        types_file: None,
        theme: Some(Default::default()),
        rust_types_file: None,
        class_less_name: None,
    }
}

/// The compiler takes the content and the collections that the loader takes. What they hold is
/// checked for both builds in [`content_and_collections_match_the_loader`], and for the loader
/// alone in the tests of uno-xaml and uno-theme-fluent.
#[test]
fn content_and_collections_compile() {
    let job = in_memory_job();
    let refused: Vec<_> = [
        // CommandBar.PrimaryCommands
        r#"<CommandBar><AppBarToggleButton Label="btn1"/><AppBarButton Label="btn2"/><CommandBar.SecondaryCommands><AppBarToggleButton Label="btn3"/><AppBarButton Label="btn4"/></CommandBar.SecondaryCommands></CommandBar>"#,
        r#"<CommandBar><AppBarButton Label="Primary"/></CommandBar>"#,
        r#"<CommandBar><CommandBar.Content><TextBlock Text="Title"/></CommandBar.Content><AppBarButton Label="Add"/><AppBarSeparator/><AppBarToggleButton Label="Favorite"/></CommandBar>"#,
        // IconSourceElement.IconSource, MenuFlyoutItem.Text
        r#"<IconSourceElement><SymbolIconSource Symbol="Add"/></IconSourceElement>"#,
        "<Button><Button.Flyout><MenuFlyout><MenuFlyoutItem>Open</MenuFlyoutItem></MenuFlyout></Button.Flyout></Button>",
        "<Button><Button.Flyout><MenuFlyout><ToggleMenuFlyoutItem>Open</ToggleMenuFlyoutItem></MenuFlyout></Button.Flyout></Button>",
        "<Button><Button.Flyout><MenuFlyout><RadioMenuFlyoutItem>Open</RadioMenuFlyoutItem></MenuFlyout></Button.Flyout></Button>",
        // RadialGradientBrush.GradientStops
        r#"<Border><Border.Background><RadialGradientBrush><GradientStop Color="Red" Offset="0"/><GradientStop Color="Green" Offset="0.5"/><GradientStop Color="Blue" Offset="1"/></RadialGradientBrush></Border.Background></Border>"#,
        r#"<Border><Border.Background><RadialGradientBrush><RadialGradientBrush.GradientStops><GradientStop Color="Red"/><GradientStop Color="Blue" Offset="1"/></RadialGradientBrush.GradientStops></RadialGradientBrush></Border.Background></Border>"#,
        // NavigationViewItem.MenuItems
        r#"<NavigationView><NavigationView.MenuItems><NavigationViewItem Content="Parent"><NavigationViewItem.MenuItems><NavigationViewItem Content="Child"/><NavigationViewItemSeparator/><NavigationViewItemHeader Content="Header"/></NavigationViewItem.MenuItems></NavigationViewItem></NavigationView.MenuItems></NavigationView>"#,
        // The collections of geometries
        r#"<Path><Path.Data><GeometryGroup><PathGeometry><PathFigure IsClosed="True"><LineSegment/><LineSegment/></PathFigure></PathGeometry><LineGeometry/><EllipseGeometry RadiusX="2" RadiusY="2"/></GeometryGroup></Path.Data></Path>"#,
        "<Path><Path.Data><GeometryGroup><GeometryGroup.Children><LineGeometry/></GeometryGroup.Children></GeometryGroup></Path.Data></Path>",
        "<Path><Path.Data><PathGeometry><PathGeometry.Figures><PathFigure/><PathFigure/></PathGeometry.Figures></PathGeometry></Path.Data></Path>",
        r#"<Path><Path.Data><PathGeometry><PathGeometry.Figures><PathFigureCollection><PathFigure StartPoint="50,5"><PathFigure.Segments><PathSegmentCollection><ArcSegment IsLargeArc="True" SweepDirection="Clockwise" Size="45,45" Point="49.99,5"/></PathSegmentCollection></PathFigure.Segments></PathFigure></PathFigureCollection></PathGeometry.Figures></PathGeometry></Path.Data></Path>"#,
        "<Path><Path.Data><PathGeometry><PathFigure><PolyLineSegment><PolyLineSegment.Points><Point>1,2</Point><Point>3,4</Point></PolyLineSegment.Points></PolyLineSegment></PathFigure></PathGeometry></Path.Data></Path>",
        "<Polyline><Polyline.Points><Point>1,2</Point><Point>3,4</Point></Polyline.Points></Polyline>",
        "<Polygon><Polygon.Points><Point>1,2</Point><Point>3,4</Point></Polygon.Points></Polygon>",
        "<Rectangle><Rectangle.StrokeDashArray><DoubleCollection><x:Double>2</x:Double><x:Double>1</x:Double></DoubleCollection></Rectangle.StrokeDashArray></Rectangle>",
        "<ScrollViewer><ScrollViewer.ZoomSnapPoints><x:Double>1</x:Double><x:Double>2</x:Double></ScrollViewer.ZoomSnapPoints></ScrollViewer>",
        // PointCollection and DoubleCollection as text
        r#"<Polygon Points="0,0 10,10 0,10" StrokeDashArray="2,1"/>"#,
        "<Polygon><Polygon.Points>0,0 10,10 0,10</Polygon.Points><Polygon.StrokeDashArray>2 1</Polygon.StrokeDashArray></Polygon>",
        "<Polygon><Polygon.Points><PointCollection>0,0 10,10</PointCollection></Polygon.Points></Polygon>",
        "<Rectangle><Rectangle.StrokeDashArray><x:Double>2</x:Double><x:Double>1</x:Double></Rectangle.StrokeDashArray></Rectangle>",
        r#"<Border><Border.Resources><Style x:Key="S" TargetType="Polygon"><Setter Property="Points" Value="0,0 10,10"/><Setter Property="StrokeDashArray" Value="2,1"/></Style></Border.Resources></Border>"#,
        r#"<Path><Path.Data><PathGeometry><PathFigure><PolyLineSegment Points="1,2 3,4"/><PolyBezierSegment Points="1,2 3,4 5,6"/><PolyQuadraticBezierSegment Points="1,2 3,4"/></PathFigure></PathGeometry></Path.Data></Path>"#,
        // Grid definitions as text
        r#"<Grid ColumnDefinitions="*, 500px"><Grid.RowDefinitions>1*, Auto, 25</Grid.RowDefinitions></Grid>"#,
    ]
    .into_iter()
    .filter_map(|body| {
        let text = format!("<Page {XMLNS}>{body}</Page>");
        let error = uno_xamlc::compile(&job, &[("Page.xaml".into(), text)].into()).err()?;
        Some(format!("{}: {body}", error.message()))
    })
    .collect();
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// Pages that `xaml-gen` would stop at, so they are not fixture files.
#[test]
fn items_that_a_property_cannot_take_stop_the_build() {
    let job = in_memory_job();
    for (body, message) in [
        (
            "<ListView><ListView.GroupStyle>\n<GroupStyle/></ListView.GroupStyle></ListView>",
            "ListView.GroupStyle: the property has no collection to add to",
        ),
        (
            "<StackPanel><TextBlock/>\n<SolidColorBrush/></StackPanel>",
            "Children: TypeMismatch",
        ),
        (
            "<StackPanel>\n<x:String>text</x:String></StackPanel>",
            "Children: TypeMismatch",
        ),
        (
            "<StackPanel><StackPanel.Children>\n<x:Double>4</x:Double></StackPanel.Children></StackPanel>",
            "StackPanel.Children: TypeMismatch",
        ),
        (
            "<Border><Border.Background><LinearGradientBrush><LinearGradientBrush.GradientStops><GradientStopCollection>\n<Border/></GradientStopCollection></LinearGradientBrush.GradientStops></LinearGradientBrush></Border.Background></Border>",
            "TypeMismatch",
        ),
        (
            "<StackPanel><StackPanel.ChildrenTransitions><TransitionCollection>\n<EntranceThemeTransition/></TransitionCollection></StackPanel.ChildrenTransitions></StackPanel>",
            "'Microsoft.UI.Xaml.Media.Animation.TransitionCollection' is not a collection",
        ),
        (
            "<Border><Border.Resources><Storyboard x:Key=\"S\">\n<Border/></Storyboard></Border.Resources></Border>",
            "Children: InvalidArgument",
        ),
        (
            "<Border><Border.Resources><Storyboard x:Key=\"S\"><DoubleAnimationUsingKeyFrames>\n<x:String>text</x:String></DoubleAnimationUsingKeyFrames></Storyboard></Border.Resources></Border>",
            "KeyFrames: expected a key frame",
        ),
        (
            "<Border><Border.Child>\n<SolidColorBrush/></Border.Child></Border>",
            "Border.Child: TypeMismatch",
        ),
        (
            "<Border><Border.Style>\n<Style TargetType=\"Button\"/></Border.Style></Border>",
            "Border.Style: TypeMismatch",
        ),
        (
            "<Path><Path.Data><GeometryGroup>\n<Border/></GeometryGroup></Path.Data></Path>",
            "Children: TypeMismatch",
        ),
        (
            "<Border><Border.Background><RadialGradientBrush><RadialGradientBrush.GradientStops>\n<GradientStopCollection/></RadialGradientBrush.GradientStops></RadialGradientBrush></Border.Background></Border>",
            "RadialGradientBrush.GradientStops: TypeMismatch",
        ),
        (
            "<Polygon\nPoints=\"0,0 1\"/>",
            "'0,0 1' is not a valid value for Points",
        ),
        (
            "<Polygon\nPoints=\" \"/>",
            "' ' is not a valid value for Points",
        ),
        (
            "<Rectangle\nStrokeDashArray=\"2;1\"/>",
            "'2;1' is not a valid value for StrokeDashArray",
        ),
        (
            "<Polygon><Polygon.Points>\n<PointCollection>1,2,3</PointCollection></Polygon.Points></Polygon>",
            "'1,2,3' is not a valid PointCollection",
        ),
        (
            "<Border><Border.Style><Style TargetType=\"Polygon\"><Setter Property=\"Points\"\nValue=\"1\"/></Style></Border.Style></Border>",
            "'1' is not a valid value for Points",
        ),
        // WinUI has no converter for PathFigureCollection either (ObjectWriter.cpp:887-930).
        (
            "<Path><Path.Data><PathGeometry\nFigures=\"M0,0 L10,10\"/></Path.Data></Path>",
            "Figures: no string converter for 'Microsoft.UI.Xaml.Media.PathFigureCollection'",
        ),
        (
            "<Grid\nColumnDefinitions=\"*,\"/>",
            "'*,' is not a valid value for ColumnDefinitions",
        ),
        (
            "<Grid\nRowDefinitions=\"\"/>",
            "'' is not a valid value for RowDefinitions",
        ),
        (
            "<Grid\nColumnDefinitions=\"*,-1\"/>",
            "'*,-1' is not a valid value for ColumnDefinitions",
        ),
        // The definitions belong to the Grid, so a Setter has no value to hold.
        (
            "<Border><Border.Style><Style TargetType=\"Grid\"><Setter Property=\"ColumnDefinitions\"\nValue=\"*,*\"/></Style></Border.Style></Border>",
            "ColumnDefinitions: no string converter for 'Microsoft.UI.Xaml.Controls.ColumnDefinitionCollection'",
        ),
    ] {
        let text = format!("<Page {XMLNS}>{body}</Page>");
        // The loader builds an entry of a dictionary when it is read.
        let loader = match XamlReader::load(&text, None) {
            Err(error) => error,
            Ok(page) => {
                let Value::Object(border) = uno_element::UserControl::content(&page) else {
                    panic!("no content: {body}")
                };
                let Value::Object(resources) =
                    border.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
                else {
                    panic!("no resources: {body}")
                };
                ResourceDictionary::lookup(&resources, &"S".into(), Theme::Light, false);
                // The theme can record errors of its own before that.
                uno_xaml::take_deferred_errors().pop().expect(body)
            }
        };
        let error = uno_xamlc::compile(&job, &[("Page.xaml".into(), text)].into())
            .err()
            .unwrap_or_else(|| panic!("compiled: {body}"));
        assert_eq!(located(&error), located(&loader), "{body}");
        assert_eq!((error.position().line, error.message()), (2, message));
    }
}

const FAILING_ITEMS: &str = include_str!("fixtures/parity/FailingItems.xaml");

#[test]
fn a_static_resource_item_that_fails_is_recorded() {
    uno_xaml::install_styling_loader();
    uno_imaging::install_package_provider(std::ptr::null_mut(), |_, path| {
        (path.as_str() == "Skins/Empty.xaml").then_some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"/>"#,
        )
    });
    generated::register_all();
    let page = activate_type(generated::failing_items::register()).unwrap();
    assert_eq!(
        texts(&named(&page, "Items")),
        ["first", "shared", "last"].map(|text| format!("Str({text:?})"))
    );
    let recorded = uno_xaml::take_deferred_errors();
    assert!(recorded.iter().all(|e| e.position().file == "FailingItems.xaml"));
    const FAILURES: [&str; 3] = ["wrong type", "unknown key", "second use"];
    // The loader stops at the first failure, so it reads the page once for each of them.
    let expected = FAILURES.map(|failure| {
        let text: Vec<_> = FAILING_ITEMS
            .lines()
            .map(|line| {
                let other = FAILURES.iter().any(|f| line.contains(f)) && !line.contains(failure);
                if other { "" } else { line }
            })
            .collect();
        located(&XamlReader::load(&text.join("\n"), None).err().expect(failure))
    });
    assert_eq!(recorded.iter().map(located).collect::<Vec<_>>(), expected);
}

#[test]
fn string_resources_convert_to_the_property_type_as_in_the_loader() {
    let shown = both(
        "StringResources.xaml",
        || activate_type(generated::string_resources::register()).unwrap(),
        |page| {
            let mut shown: Vec<_> = [
                ("Typed", "Width"),
                ("Typed", "Margin"),
                ("Typed", "Background"),
                ("Typed", "HorizontalAlignment"),
                ("Typed", "Tag"),
                ("Text", "Text"),
                ("Element", "Width"),
                ("Custom", "Width"),
            ]
            .map(|(name, property)| show(&named(page, name), property))
            .into();
            let root = DataTemplate::load_content(&resource(page, "Template")).unwrap();
            shown.push(show(&root, "Width"));
            shown
        },
    );
    assert_eq!(
        shown,
        [
            "F64(100)",
            "Struct(Thickness(Thickness { left: 1.0, top: 2.0, right: 3.0, bottom: 4.0 }))",
            "Color { a: 255, r: 255, g: 0, b: 0 }",
            "Enum(2)",
            "Str(\"100\")",
            "Str(\"100\")",
            "F64(100)",
            "F64(50)",
            "F64(100)",
        ]
    );
}

#[test]
fn system_keys_and_a_self_named_alias_match_the_loader() {
    let (colors, width) = both(
        "SystemKeys.xaml",
        || activate_type(generated::system_keys::register()).unwrap(),
        |page| {
            let color =
                |name| match named(page, name).get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) {
                    Value::Object(brush) => SolidColorBrush::color(&brush).unwrap(),
                    other => panic!("{name}: {other:?}"),
                };
            let Value::F64(width) =
                named(page, "Aliased").get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH))
            else {
                panic!("no width")
            };
            (["Accent", "BaseHigh", "Foreground"].map(color), width)
        },
    );
    let argb = |a, r, g, b| Color { a, r, g, b };
    assert_eq!(
        colors,
        [
            argb(0xFF, 0x00, 0x78, 0xD7),
            argb(0xFF, 0, 0, 0),
            argb(0xDE, 0, 0, 0)
        ]
    );
    assert_eq!(width, 32.0);
    // Nothing else on the page needs this unit.
    assert!(generated::theme::BY_USE_UNITS.contains(&"PriorityDefault/Slider_themeresources.xaml"));
}

/// The loader has no x:Bind, so this page has no loader result.
#[test]
fn x_bind_calls_compile_with_theme_selection_on() {
    generated::register_all();
    let page = activate_type(generated::call_page::register()).unwrap();
    uno_element::Page::component(&page)
        .unwrap()
        .downcast::<generated::call_page::CallPage>()
        .unwrap()
        .update_bindings();
    for (name, expected) in [("LastLiteral", "Titlex"), ("Brace", "Title}{")] {
        let Value::Str(text) = uno_element::TextBlock::text(&named(&page, name)) else {
            panic!("{name} has no text")
        };
        assert_eq!(&*text, expected, "{name}");
    }
}

/// Only attribute values resolve, plus the text of the three bitmap URI properties.
#[test]
fn ms_resource_attributes_show_the_localized_value_as_in_the_loader() {
    let shown = both(
        "MsResource.xaml",
        || activate_type(generated::ms_resource::register()).unwrap(),
        |page| {
            let mut shown: Vec<_> = ["Text", "Spaced", "Missing", "Node", "InlineNode"]
                .map(|name| show(&named(page, name), "Text"))
                .into();
            for name in ["Typed", "Styled"] {
                shown.push(show(&named(page, name), "Width"));
            }
            let setters = Style::setters(&resource(page, "Localized"));
            let setter = SetterBaseCollection::get_at(&setters, 0).unwrap();
            shown.push(format!("{:?}", Setter::value(&setter)));
            let Value::Object(image) =
                named(page, "Image").get_value(PropertyIndex(PROP_IMAGE_SOURCE))
            else {
                panic!("no Image.Source")
            };
            for uri in [
                HyperlinkButton::navigate_uri(&named(page, "Link")),
                BitmapImage::uri_source(&image),
                BitmapImage::uri_source(&resource(page, "Bitmap")),
                BitmapImage::uri_source(&resource(page, "BitmapFile")),
                BitmapImage::uri_source(&resource(page, "BitmapNode")),
                BitmapIcon::uri_source(&named(page, "Icon")),
                BitmapIcon::uri_source(&named(page, "IconFile")),
                BitmapIconSource::uri_source(&resource(page, "IconSource")),
            ] {
                shown.push(uri.unwrap().to_string());
            }
            let root = DataTemplate::load_content(&resource(page, "Template")).unwrap();
            shown.push(show(&root, "Text"));
            for record in diagnostics::take_records() {
                if record.kind == DiagnosticKind::ResourceUnresolved {
                    shown.push(format!("unresolved {}", record.key_or_path));
                }
            }
            shown
        },
    );
    let logo = "ms-appx:///Assets/logo.png";
    assert_eq!(
        shown,
        [
            "Str(\"Hi\")",
            "Str(\"Hi\")",
            "Str(\"\")",
            "Str(\"ms-resource:Greeting\")",
            "Str(\"ms-resource:Greeting\")",
            "F64(120)",
            "F64(120)",
            "F64(120)",
            "ms-resource:Greeting",
            logo,
            logo,
            logo,
            logo,
            logo,
            logo,
            logo,
            "Str(\"Hi\")",
            "unresolved ms-resource:Nope",
        ]
    );
}

thread_local! {
    /// The handlers that ran, with the IsChecked that each one saw.
    static CHECKED: std::cell::RefCell<Vec<(&'static str, Option<bool>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub fn log_checked(name: &'static str, sender: &DependencyObject) {
    let checked = uno_element::buttons::ToggleButton::is_checked(sender);
    CHECKED.with_borrow_mut(|log| log.push((name, checked)));
}

/// The loader's connector for the handlers of EventOrder.xaml.
fn connect_event(
    _: &Element,
    target: &Element,
    event: uno_props::EventIndex,
    handler: &str,
) -> bool {
    const NAMES: [&str; 5] = [
        "OnTemplate",
        "OnEntry",
        "OnPropertyFirst",
        "OnEventFirst",
        "OnLazy",
    ];
    extern "C" fn checked(
        ctx: *mut std::ffi::c_void,
        sender: &DependencyObject,
        _: &mut uno_props::RoutedEventArgs,
    ) {
        log_checked(NAMES[ctx as usize], sender);
    }
    let Some(index) = NAMES.iter().position(|name| *name == handler) else {
        return false;
    };
    let ctx = index as *mut std::ffi::c_void;
    uno_element::UIElement::add_handler(target, event, checked, ctx, None, false);
    true
}

/// What the handlers of EventOrder.xaml see while the page is created, and after that.
fn event_order(compiled: bool) -> Vec<(&'static str, Option<bool>)> {
    use uno_element::buttons::ToggleButton;
    std::thread::spawn(move || {
        let page = if compiled {
            generated::register_all();
            activate_type(generated::event_order::register()).unwrap()
        } else {
            let page = uno_element::Page::create();
            let text = include_str!("fixtures/parity/EventOrder.xaml");
            let options = ParseOptions::untrusted();
            XamlReader::load_into_with_events(text, None, &options, &page, connect_event).unwrap();
            page
        };
        let template = resource(&page, "Template");
        let mut boxes = vec![
            named(&page, "PropertyFirst"),
            named(&page, "EventFirst"),
            DataTemplate::load_content(&template).unwrap(),
            DataTemplate::load_content(&template).unwrap(),
            resource(&page, "Entry"),
            // The lookup builds the deferred element.
            named(&page, "Lazy"),
        ];
        CHECKED.with_borrow_mut(|log| log.push(("created", None)));
        for element in boxes.drain(..) {
            ToggleButton::set_is_checked(&element, Some(false)).unwrap();
            ToggleButton::set_is_checked(&element, Some(true)).unwrap();
        }
        CHECKED.take()
    })
    .join()
    .unwrap()
}

/// WinUI's scanner gives the events of an element before its properties (XamlScanner.cpp:408-416,
/// XamlSortedAttributes.h:19-39), so a value set in markup raises them.
#[test]
fn events_connect_before_properties_as_in_the_loader() {
    let once = [
        "OnPropertyFirst",
        "OnEventFirst",
        "OnTemplate",
        "OnTemplate",
        "OnEntry",
        "OnLazy",
    ];
    // Each handler runs once for the value in the markup and once for the later change.
    let mut expected: Vec<_> = once.iter().map(|name| (*name, Some(true))).collect();
    expected.push(("created", None));
    expected.extend(once.iter().map(|name| (*name, Some(true))));
    assert_eq!(event_order(false), expected, "loader");
    assert_eq!(event_order(true), expected, "compiled");
}

/// The style is linked because the page has tooltips; theme_units.rs proves the other causes.
/// No fonts are installed here: compiled_popups.rs compares the bounds with real text.
#[test]
fn tool_tips_from_markup_and_uid_open_as_in_the_loader() {
    use uno_element::{
        AcrylicBrush, ContentControl, ContentRoot, Control, Popup, TextBlock, ToolTip, UIElement,
        XamlCompositionBrushBase, composition_target, window_input,
    };
    use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind};

    extern "C" fn noop(_: *mut std::ffi::c_void) {}

    let shown = both(
        "ToolTips.xaml",
        || activate_type(generated::tool_tips::register()).unwrap(),
        |page| {
            let queue =
                uno_dispatch::DispatcherQueue::create_on_current_thread(uno_host::HostCallbacks {
                    ctx: std::ptr::null_mut(),
                    wake: noop,
                    request_frame: noop,
                });
            let root = Rc::new(ContentRoot::new());
            root.set_size(uno_types::SizeF {
                width: 600.0,
                height: 600.0,
            });
            root.set_root_visual(Some(page.clone())).unwrap();
            let mut now = 0;
            // Moves the mouse and returns the open tooltip after 1.6 seconds of frames, which is
            // longer than the open delay and the template's fades.
            let mut rest_at = |x: f64, y: f64| {
                uno_element::update_layout(&root).unwrap();
                let event = InputEvent::new(InputKind::PointerMove, now).with_pointer(
                    1,
                    PointerDeviceKind::Mouse,
                    x,
                    y,
                );
                window_input(&root, &event).unwrap();
                for _ in 0..100 {
                    now += 16_000_000;
                    queue.pump(now).unwrap();
                    composition_target::prepare_frame(&root, now).unwrap();
                }
                let mut open = VisualTreeHelper::get_open_popups(&root);
                assert!(open.len() < 2, "one tooltip at a time");
                open.pop().map(|popup| Popup::child(&popup).unwrap())
            };
            ["Attribute", "Element", "Uid", "Replaced"].map(|name| {
                let owner = named(page, name);
                uno_element::update_layout(&root).unwrap();
                let at = UIElement::transform_to_visual(&owner, None);
                let tool_tip = rest_at(at.offset_x + 50.0, at.offset_y + 20.0).expect(name);
                assert!(ToolTip::is_open(&tool_tip), "{name}");
                assert!(Control::template_root(&tool_tip).is_some(), "{name}");
                let text = match ContentControl::content(&tool_tip) {
                    Value::Object(block) => TextBlock::text(&block),
                    text => text,
                };
                let Value::Object(background) =
                    tool_tip.get_value(PropertyIndex(PROP_CONTROL_BACKGROUND))
                else {
                    panic!("{name}: no Background")
                };
                let at = UIElement::transform_to_visual(&tool_tip, None);
                let size = UIElement::render_size(&tool_tip);
                let shown = (
                    format!("{text:?}"),
                    [at.offset_x, at.offset_y, size.width.into(), size.height.into()],
                    [
                        AcrylicBrush::tint_color(&background),
                        XamlCompositionBrushBase::fallback_color(&background),
                    ]
                    .map(|color| format!("{color:?}")),
                );
                assert!(rest_at(590.0, 590.0).is_none(), "{name} closes");
                shown
            })
        },
    );
    assert_eq!(
        shown.map(|(text, ..)| text),
        [
            "Str(\"From an attribute\")",
            "Str(\"From an element\")",
            "Str(\"From x:Uid\")",
            "Str(\"Replaced by x:Uid\")",
        ]
    );
}

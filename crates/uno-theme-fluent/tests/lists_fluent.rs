//! Default list templates and item chrome under the embedded Fluent dictionaries (CTRL-02).
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ListViewBaseItemChrome.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CheckBox.cs

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::buttons::{CheckBox, ToggleButton};
use uno_element::selectors::grid_view::GridView;
use uno_element::selectors::grid_view_item::GridViewItem;
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::list_view_item::ListViewItem;
use uno_element::selectors::selector::Selector;
use uno_element::{ContentControl, ContentPresenter, Control, ItemCollection, ItemsControl, UIElement};
use uno_element::{Panel, RenderTargetBitmap, StackPanel, UIElementCollection};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_CONTROL_BACKGROUND, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_LISTVIEWITEMPRESENTER_DISABLEDOPACITY, PROP_PANEL_BACKGROUND,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{Application, ResourceDictionary};

fn window(width: usize) -> HeadlessHost {
    let host = HeadlessHost::new(width as f32, 140.0, 1.0).expect("headless host");
    let dictionary = uno_theme_fluent::install().expect("Fluent theme");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources)
        .iter()
        .any(|merged| merged.ptr_eq(&dictionary))
    {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    host
}

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    pixels[i..i + 4].try_into().expect("pixel")
}

fn show_grid(host: &mut HeadlessHost) -> [Strong<DependencyObject>; 4] {
    let grid = GridView::create();
    let items = ItemsControl::items(&grid);
    let cells = ["One", "Two", "Three", "Four"].map(|text| {
        let item = GridViewItem::create();
        ContentControl::set_content(&item, Value::Str(text.into())).expect("content");
        ItemCollection::append(&items, Value::Object(item.clone()));
        item
    });
    Selector::set_selected_index(&grid, 2).expect("select third item");
    host.set_content(grid).expect("GridView");
    host.run_until_idle().expect("settles");
    cells
}

#[test]
fn fluent_grid_view_wraps_items() {
    let mut host = window(110);
    let items = show_grid(&mut host);
    let frame = host.pixels();
    for (index, item) in items.iter().enumerate() {
        let position = UIElement::transform_to_visual(item, None);
        let x = index % 2 * 48;
        let y = index / 2 * 48;
        assert_eq!((position.offset_x as usize, position.offset_y as usize), (x, y));
        assert_eq!(UIElement::render_size(item).width, 44.0);
        assert_eq!(pixel(&frame, 110, x, y + 22)[3] > 0, index == 2, "selection border");
    }
}

#[test]
fn grid_selection_border_draws_over_opaque_content() {
    use uno_element::Border;
    use uno_meta::tables::{PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH};

    let mut host = window(110);
    let grid = GridView::create();
    let item = GridViewItem::create();
    let content = Border::create();
    let red = SolidColorBrush::from_string("#FFFF0000").expect("opaque red");
    content.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(red)).unwrap();
    for property in [PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_HEIGHT] {
        content.set_value(PropertyIndex(property), Value::F64(44.0)).unwrap();
    }
    ContentControl::set_content(&item, Value::Object(content)).unwrap();
    ItemCollection::append(&ItemsControl::items(&grid), Value::Object(item));
    host.set_content(grid.clone()).unwrap();
    host.run_until_idle().unwrap();
    let center = pixel(&host.pixels(), 110, 22, 22);
    assert_eq!(pixel(&host.pixels(), 110, 1, 22), center);
    Selector::set_selected_index(&grid, 0).unwrap();
    host.run_until_idle().unwrap();
    assert_ne!(pixel(&host.pixels(), 110, 1, 22), center, "selection covers the content edge");
    assert_eq!(pixel(&host.pixels(), 110, 22, 22), center);
    Selector::set_selected_index(&grid, -1).unwrap();
    host.run_until_idle().unwrap();
    assert_eq!(pixel(&host.pixels(), 110, 1, 22), center);
}

#[test]
fn grid_presenter_clips_the_backplate_at_rounded_corners() {
    let mut host = window(110);
    let grid = GridView::create();
    let item = GridViewItem::create();
    let background = SolidColorBrush::from_string("#FF000000").expect("opaque brush");
    item.set_value(PropertyIndex(PROP_CONTROL_BACKGROUND), Value::Object(background)).expect("background");
    ItemCollection::append(&ItemsControl::items(&grid), Value::Object(item));
    host.set_content(grid).expect("GridView");
    host.run_until_idle().expect("settles");
    let frame = host.pixels();
    // Uno's 4px corner at scale 1 has about 30% coverage at (1, 0). The
    // backplate fill, background clip and presenter clip each contribute it.
    let alpha = pixel(&frame, 110, 1, 0)[3];
    assert!(alpha.abs_diff(7) <= 4, "rounded backplate edge alpha {alpha}");
    assert_eq!(pixel(&frame, 110, 5, 0)[3], 255);
}

#[test]
fn auto_sized_grid_cells_accommodate_scaled_labels() {
    let mut host = window(480);
    uno_text::set_text_scale_factor(2.0);
    let items = show_grid(&mut host);
    for item in items {
        let presenter = Control::template_root(&item).expect("item presenter");
        let text = ContentPresenter::child(&presenter).expect("text");
        assert!(!UIElement::needs_clip(&text), "scaled text should fit the presenter");
        assert!(UIElement::render_size(&text).width <= UIElement::render_size(&item).width);
    }
}

#[test]
fn selected_list_view_item_draws_selection_chrome() {
    let mut host = window(300);
    let list = ListView::create();
    let item = ListViewItem::create();
    ContentControl::set_content(&item, Value::Str("Inbox".into())).expect("content");
    ItemCollection::append(&ItemsControl::items(&list), Value::Object(item.clone()));
    host.set_content(list.clone()).expect("ListView");
    host.run_until_idle().expect("settles");
    let normal = host.pixels();
    Selector::set_selected_index(&list, 0).expect("select");
    host.run_until_idle().expect("settles");
    let selected = host.pixels();
    let text = ContentPresenter::child(&Control::template_root(&item).expect("presenter")).expect("text");
    assert_eq!(UIElement::transform_to_visual(&text, None).offset_x, 16.0);
    assert_ne!(
        pixel(&normal, 300, 100, 20),
        pixel(&selected, 300, 100, 20),
        "backplate"
    );
    assert_ne!(
        pixel(&selected, 300, 5, 20),
        pixel(&selected, 300, 100, 20),
        "indicator"
    );
    assert_eq!(
        pixel(&normal, 300, 2, 20),
        pixel(&selected, 300, 2, 20),
        "outside backplate"
    );
}

#[test]
fn list_box_draws_background() {
    let mut host = window(300);
    let list = ListBox::create();
    host.set_content(list.clone()).expect("ListBox");
    host.run_until_idle().expect("settles");
    let Value::Object(brush) = list.get_value(PropertyIndex(PROP_CONTROL_BACKGROUND)) else {
        panic!("missing ListBox background");
    };
    let color = SolidColorBrush::color(&brush).expect("solid brush");
    assert_ne!(color.a, 0);
    assert_eq!(
        pixel(&host.pixels(), 300, 150, 70),
        [color.r, color.g, color.b, color.a]
    );
}

// Given_CheckBox.cs uses the same disabled, checked control in all three comparisons.
fn set_enabled(control: &DependencyObject, enabled: bool) {
    control.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(enabled)).expect("IsEnabled");
}

fn disabled_check_box(label: &str) -> Strong<DependencyObject> {
    let check = CheckBox::create();
    ContentControl::set_content(&check, Value::Str(label.into())).expect("Content");
    ToggleButton::set_is_checked(&check, Some(true)).expect("IsChecked");
    set_enabled(&check, false);
    check
}

fn add_item(list: &DependencyObject, check: &Strong<DependencyObject>, enabled: bool) -> Strong<DependencyObject> {
    let item = ListViewItem::create();
    ContentControl::set_content(&item, Value::Object(check.clone())).expect("Content");
    if !enabled {
        set_enabled(&item, false);
    }
    ItemCollection::append(&ItemsControl::items(list), Value::Object(item.clone()));
    item
}

fn load_checks(host: &mut HeadlessHost, controls: &[&Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let root = StackPanel::create();
    root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(2)).expect("Dark");
    let black = SolidColorBrush::from_string("#FF000000").expect("black");
    root.set_value(PropertyIndex(PROP_PANEL_BACKGROUND), Value::Object(black)).expect("Background");
    let children = Panel::children(&root).expect("Children");
    for control in controls {
        UIElementCollection::append(&children, Value::Object((*control).clone())).expect("append");
    }
    host.set_content(root.clone()).expect("StackPanel");
    host.run_until_idle().expect("loaded");
    root
}

fn screenshot(host: &HeadlessHost, root: &Strong<DependencyObject>) -> std::rc::Rc<[u8]> {
    let queue = DispatcherQueue::get_for_current_thread().expect("dispatcher");
    let mut bitmap = RenderTargetBitmap::new(host.drawing_factory());
    let render = bitmap.render_async(root).expect("RenderAsync");
    queue.pump(queue.now_ns().unwrap_or(0)).expect("render pump");
    render.get_results().expect("rendered");
    assert_eq!(bitmap.pixel_width(), 300);
    let pixels = bitmap.get_pixels_async().expect("GetPixelsAsync");
    queue.pump(queue.now_ns().unwrap_or(0)).expect("pixel pump");
    pixels.get_results().expect("BGRA8").clone()
}

/// GetCheckFillPoint samples three pixels below the top, clear of the check glyph.
fn fill_point(check: &Strong<DependencyObject>, root: &Strong<DependencyObject>) -> (usize, usize) {
    let fill = Control::get_template_child(check, "NormalRectangle").expect("NormalRectangle");
    let transform = UIElement::transform_to_visual(&fill, Some(root));
    let x = f64::from(UIElement::render_size(&fill).width) / 2.0;
    (
        (x * transform.m11 + 3.0 * transform.m21 + transform.offset_x) as usize,
        (x * transform.m12 + 3.0 * transform.m22 + transform.offset_y) as usize,
    )
}

fn check_fill(pixels: &[u8], (x, y): (usize, usize)) -> [u8; 4] {
    let color = pixel(pixels, 300, x, y);
    assert!(color[..3].iter().any(|&channel| channel > 12), "black background at ({x}, {y})");
    color
}

fn assert_fill(pixels: &[u8], (x, y): (usize, usize), expected: [u8; 4]) {
    let actual = pixel(pixels, 300, x, y);
    assert!(
        actual.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 8),
        "CheckBox fill at ({x}, {y}) expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn when_disabled_in_disabled_list_view_matches_standalone() {
    let mut host = window(300);
    let standalone = disabled_check_box("Standalone");
    let in_list = disabled_check_box("InList");
    let list = ListView::create();
    set_enabled(&list, false);
    add_item(&list, &in_list, true);
    let root = load_checks(&mut host, &[&standalone, &list]);
    let pixels = screenshot(&host, &root);
    let expected = check_fill(&pixels, fill_point(&standalone, &root));
    assert_fill(&pixels, fill_point(&in_list, &root), expected);
}

#[test]
fn when_list_view_item_locally_disabled_matches_enabled() {
    let mut host = window(300);
    let enabled = disabled_check_box("Enabled item");
    let disabled = disabled_check_box("Disabled item");
    let list = ListView::create();
    add_item(&list, &enabled, true);
    add_item(&list, &disabled, false);
    let root = load_checks(&mut host, &[&list]);
    let pixels = screenshot(&host, &root);
    let expected = check_fill(&pixels, fill_point(&enabled, &root));
    assert_fill(&pixels, fill_point(&disabled, &root), expected);
}

#[test]
fn when_list_view_item_disabled_after_load_content_dimmed() {
    let mut host = window(300);
    let check = disabled_check_box("Item");
    let list = ListView::create();
    let item = add_item(&list, &check, true);
    let root = load_checks(&mut host, &[&list]);
    let point = fill_point(&check, &root);
    let enabled = check_fill(&screenshot(&host, &root), point);
    set_enabled(&item, false);
    host.run_until_idle().expect("disabled");
    let presenter = Control::template_root(&item).expect("ListViewItemPresenter");
    let Value::F64(opacity) = presenter.get_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_DISABLEDOPACITY)) else {
        panic!("missing DisabledOpacity");
    };
    assert!((opacity - 0.3).abs() < 1e-6, "Fluent ListViewItemDisabledThemeOpacity");
    let dim = |channel: u8| (f64::from(channel) * opacity).round() as u8;
    let dimmed = [dim(enabled[0]), dim(enabled[1]), dim(enabled[2]), 255];
    assert_fill(&screenshot(&host, &root), point, dimmed);
    set_enabled(&item, true);
    host.run_until_idle().expect("enabled");
    assert_fill(&screenshot(&host, &root), point, enabled);
}

/// A list with three items before a Button in `panel`, in a window 140 high.
fn free_list_box(panel: &str) -> (HeadlessHost, Vec<Strong<DependencyObject>>) {
    let root = uno_xaml::XamlReader::load(
        &format!(
            r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">{panel}</Grid>"#
        ),
        None,
    )
    .expect("XamlReader.Load");
    let mut host = window(300);
    host.set_content(root.clone()).expect("content");
    host.run_until_idle().expect("settles");
    let elements = ["List", "One", "Two", "Three", "Next"]
        .map(|name| uno_element::FrameworkElement::find_name(&root, name).expect(name));
    (host, elements.into())
}

const FREE_LIST_BOX: &str = r#"<ListBox x:Name="List" SelectedIndex="0">
    <ListBoxItem x:Name="One" Content="One" /><ListBoxItem x:Name="Two" Content="Two" />
    <ListBoxItem x:Name="Three" Content="Three" /></ListBox>"#;

/// The top and the height in the window.
fn vertical(element: &Strong<DependencyObject>) -> (f64, f64) {
    (UIElement::transform_to_visual(element, None).offset_y, f64::from(UIElement::render_size(element).height))
}

/// `OrientedVirtualizingPanel_Partial.cpp:1235-1237`: unlimited height leaves the offset at 0, so
/// the list is as large as its items.
#[test]
fn a_list_box_in_a_stack_panel_is_drawn() {
    let (host, elements) =
        free_list_box(&format!(r#"<StackPanel>{FREE_LIST_BOX}<Button x:Name="Next" Content="Next" /></StackPanel>"#));
    let [list, one, two, three, next] = &elements[..] else { panic!("five elements") };
    let (top, height) = vertical(list);
    let items: f64 = [one, two, three].map(|item| vertical(item).1).iter().sum();
    assert!(items > 0.0, "the items have a height");
    assert_eq!((top, height), (0.0, items), "the list is as high as its items");
    assert_eq!(vertical(next).0, height, "the Button starts where the list ends");
    let frame = host.pixels();
    let right_of_text = |item| {
        let (top, height) = vertical(item);
        pixel(&frame, 300, 250, (top + height / 2.0) as usize)
    };
    assert_ne!(right_of_text(one), right_of_text(two), "the selected item is painted");
    assert!(right_of_text(one)[3] > 0, "the selected item is painted");
}

#[test]
fn a_list_box_in_an_auto_row_leaves_the_rest_to_the_star_row() {
    let (_host, elements) = free_list_box(&format!(
        r#"<Grid.RowDefinitions><RowDefinition Height="Auto" /><RowDefinition Height="*" /></Grid.RowDefinitions>
           {FREE_LIST_BOX}<Border x:Name="Next" Grid.Row="1" />"#
    ));
    let [list, one, two, three, next] = &elements[..] else { panic!("five elements") };
    let height = vertical(list).1;
    let items: f64 = [one, two, three].map(|item| vertical(item).1).iter().sum();
    assert_eq!(height, items, "the list is as high as its items");
    assert_eq!(vertical(next), (height, 140.0 - height), "the star row gets the rest");
}

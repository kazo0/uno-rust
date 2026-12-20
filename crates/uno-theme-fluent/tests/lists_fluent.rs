//! Default list templates and item chrome under the embedded Fluent dictionaries (CTRL-02).
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ListViewBaseItemChrome.cpp

use uno_base::Strong;
use uno_element::selectors::grid_view::GridView;
use uno_element::selectors::grid_view_item::GridViewItem;
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::list_view_item::ListViewItem;
use uno_element::selectors::selector::Selector;
use uno_element::{ContentControl, ContentPresenter, Control, ItemCollection, ItemsControl, UIElement};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_CONTROL_BACKGROUND;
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

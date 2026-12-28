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
    window_of(width, 140)
}

fn window_of(width: usize, height: usize) -> HeadlessHost {
    let host = HeadlessHost::new(width as f32, height as f32, 1.0).expect("headless host");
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

/// Keys in a list between two Buttons (261228-g46): Tab keeps the selection and lands on the
/// selected item, and the arrow keys go on from there.
mod keyboard {
    use super::*;
    use std::cell::Cell;
    use std::ffi::c_void;
    use uno_element::keyboard::{VIRTUAL_KEY_MODIFIER_CONTROL as CTRL, VIRTUAL_KEY_MODIFIER_SHIFT as SHIFT};
    use uno_element::{EventIndex, FocusManager, FrameworkElement, RoutedEventArgs, VisualTreeHelper};
    use uno_host::input_event::{InputEvent, InputKind};
    use uno_meta::tables::EVENT_SELECTOR_SELECTIONCHANGED;

    const VK_TAB: u32 = 9;
    const VK_DOWN: u32 = 40;
    const LISTS: [&str; 3] = ["ListBox", "ListView", "GridView"];

    thread_local! {
        static CHANGES: Cell<u32> = const { Cell::new(0) };
    }

    extern "C" fn count_change(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        CHANGES.set(CHANGES.get() + 1);
    }

    struct Page {
        host: HeadlessHost,
        root: Strong<DependencyObject>,
        list: Strong<DependencyObject>,
    }

    impl Page {
        /// A `kind` list of `count` items, 120 wide and 300 high, between two Buttons, with the
        /// focus on the first one.
        fn new(kind: &str, count: usize, attributes: &str, properties: &str) -> Page {
            let items: String = (0..count).map(|index| format!(r#"<{kind}Item Content="{index}" />"#)).collect();
            let root = uno_xaml::XamlReader::load(
                &format!(
                    r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
                        <Button x:Name="Before" Content="Before" />
                        <{kind} x:Name="List" Width="120" Height="300" {attributes}>{properties}{items}</{kind}>
                        <Button x:Name="After" Content="After" /></StackPanel>"#
                ),
                None,
            )
            .expect("XamlReader.Load");
            let mut host = window_of(300, 500);
            host.set_content(root.clone()).expect("content");
            host.run_until_idle().expect("settles");
            let list = FrameworkElement::find_name(&root, "List").expect("List");
            UIElement::add_handler(
                &list,
                EventIndex(EVENT_SELECTOR_SELECTIONCHANGED),
                count_change,
                std::ptr::null_mut(),
                None,
                false,
            );
            let before = FrameworkElement::find_name(&root, "Before").expect("Before");
            assert!(UIElement::focus(&before, uno_element::FocusState::Keyboard));
            host.run_until_idle().expect("settles");
            CHANGES.set(0);
            Page { host, root, list }
        }

        fn press(&mut self, key: u32, modifiers: u32) {
            for kind in [InputKind::KeyDown, InputKind::KeyUp] {
                let event = InputEvent::new(kind, 1_000_000).with_key(key, 0, 1).with_modifiers(modifiers);
                self.host.input(&event).expect("key");
            }
            self.host.run_until_idle().expect("settles");
        }

        fn focused(&self) -> Strong<DependencyObject> {
            FocusManager::get_focused_element(&self.host.content_root().xaml_root()).expect("focus")
        }

        fn focus_is_on(&self, name: &str) -> bool {
            self.focused().ptr_eq(&FrameworkElement::find_name(&self.root, name).expect(name))
        }

        /// `(SelectedIndex, index of the item with the focus)`.
        fn state(&self) -> (i32, i32) {
            let mut current = Some(self.focused());
            while let Some(element) = current {
                let index = ItemsControl::index_from_container(&self.list, &element);
                if index >= 0 {
                    return (Selector::selected_index(&self.list), index);
                }
                current = VisualTreeHelper::get_parent(&element);
            }
            (Selector::selected_index(&self.list), -1)
        }
    }

    #[test]
    fn tab_lands_on_the_selected_item_and_keeps_the_selection() {
        for kind in LISTS {
            let mut page = Page::new(kind, 6, r#"SelectedIndex="3""#, "");
            page.press(VK_TAB, 0);
            assert_eq!(page.state(), (3, 3), "{kind} Tab");
            assert_eq!(CHANGES.get(), 0, "{kind}: Tab raises no SelectionChanged");
            page.press(VK_TAB, 0);
            assert!(page.focus_is_on("After"), "{kind}: one tab stop");
            page.press(VK_TAB, SHIFT);
            assert_eq!(page.state(), (3, 3), "{kind} Shift+Tab");
            page.press(VK_TAB, SHIFT);
            assert!(page.focus_is_on("Before"), "{kind}: one tab stop backwards");
            assert_eq!(CHANGES.get(), 0, "{kind}: Shift+Tab raises no SelectionChanged");
        }
    }

    #[test]
    fn arrows_go_on_from_the_selected_item_after_tab() {
        for (kind, below) in [("ListBox", 4), ("ListView", 4), ("GridView", 5)] {
            let mut page = Page::new(kind, 6, r#"SelectedIndex="3""#, "");
            page.press(VK_TAB, 0);
            page.press(VK_DOWN, 0);
            assert_eq!(page.state(), (below, below), "{kind} Down");
            page.press(VK_TAB, 0);
            assert!(page.focus_is_on("After"), "{kind}");
            assert_eq!(page.state().0, below, "{kind}: the selection stays");
        }
    }

    #[test]
    fn tab_without_a_selection_selects_nothing() {
        // Tab goes back to the last focused item: `Selector::GetFirstFocusableElementOverride`
        // (Selector_Partial.cpp:3921-3943) for ListBox. For ListView and GridView `OnGettingFocus`
        // redirects only to a selected item (ListViewBase_Partial.cpp:2872-2893), but the focus
        // search already finds the last focused one (`GetFocusableElement`, :1078-1137).
        for (kind, down) in [("ListBox", 2), ("ListView", 2), ("GridView", 4)] {
            let mut page = Page::new(kind, 6, "", "");
            page.press(VK_TAB, 0);
            assert_eq!(page.state(), (-1, 0), "{kind} Tab");
            page.press(VK_DOWN, CTRL);
            page.press(VK_DOWN, CTRL);
            assert_eq!(page.state(), (-1, down), "{kind} Ctrl+Down twice");
            page.press(VK_TAB, 0);
            assert!(page.focus_is_on("After"), "{kind}");
            page.press(VK_TAB, SHIFT);
            assert_eq!(page.state(), (-1, down), "{kind} Shift+Tab");
            assert_eq!(CHANGES.get(), 0, "{kind}");
        }
    }

    #[test]
    fn tab_returns_to_the_last_focused_item_when_the_selection_does_not_follow() {
        for kind in LISTS {
            let mut page = Page::new(kind, 6, r#"SelectedIndex="3" SingleSelectionFollowsFocus="False""#, "");
            page.press(VK_TAB, 0);
            assert_eq!(page.state(), (3, 3), "{kind}: SelectedIndex moved the last focused item");
            page.press(VK_DOWN, 0);
            let (_, focused) = page.state();
            page.press(VK_TAB, 0);
            page.press(VK_TAB, SHIFT);
            assert_eq!(page.state(), (3, focused), "{kind} Shift+Tab");
        }
    }

    #[test]
    fn tab_goes_to_a_button_in_the_header() {
        let mut page = Page::new(
            "ListView",
            6,
            r#"SelectedIndex="3""#,
            r#"<ListView.Header><Button x:Name="Header" Content="Header" /></ListView.Header>"#,
        );
        page.press(VK_TAB, 0);
        assert!(page.focus_is_on("Header"), "the header comes before the items");
        assert_eq!(page.state().0, 3);
        assert_eq!(CHANGES.get(), 0);
    }

    #[test]
    fn many_arrows_in_a_long_list_lose_no_key() {
        // Each GridView row of 120 holds two items.
        for (kind, step, presses) in [("ListView", 1, 60), ("GridView", 2, 60)] {
            let mut page = Page::new(kind, 200, r#"SelectedIndex="0""#, "");
            page.press(VK_TAB, 0);
            for press in 1..=presses {
                page.press(VK_DOWN, 0);
                assert_eq!(page.state(), (press * step, press * step), "{kind} press {press}");
            }
        }
    }
}

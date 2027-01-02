//! Default list templates and item chrome under the embedded Fluent dictionaries (CTRL-02).
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ListViewBaseItemChrome.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CheckBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_FlipView.StackPanelItemsPanel_13944.cs

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::buttons::{CheckBox, ToggleButton};
use uno_element::scrolling::ScrollViewer;
use uno_element::selectors::grid_view::GridView;
use uno_element::selectors::grid_view_item::GridViewItem;
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::list_view_item::ListViewItem;
use uno_element::selectors::selector::Selector;
use uno_element::{ContentControl, ContentPresenter, Control, ItemCollection, ItemsControl, UIElement};
use uno_element::{Panel, RenderTargetBitmap, StackPanel, UIElementCollection};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_CONTROL_BACKGROUND, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_LISTVIEWITEMPRESENTER_DISABLEDOPACITY, PROP_PANEL_BACKGROUND,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::framework_theming::FixedSystemSettings;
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

// ---- A finger that is taken from a control (13-10) ----

/// A template that shows its state: the one of the port draws none.
const HEADER: &str = r#"<ListViewHeaderItem><ListViewHeaderItem.Template><ControlTemplate><Border x:Name="Look" Height="40" Background="White">
    <VisualStateManager.VisualStateGroups><VisualStateGroup x:Name="CommonStates">
        <VisualState x:Name="Normal" />
        <VisualState x:Name="PointerOver"><VisualState.Setters><Setter Target="Look.Background" Value="Blue" /></VisualState.Setters></VisualState>
        <VisualState x:Name="Pressed"><VisualState.Setters><Setter Target="Look.Background" Value="Red" /></VisualState.Setters></VisualState>
    </VisualStateGroup></VisualStateManager.VisualStateGroups></Border></ControlTemplate></ListViewHeaderItem.Template></ListViewHeaderItem>"#;

/// Each control that looks different under a finger.
const PRESSED_LOOKS: [(&str, &str); 16] = [
    ("ListBox", r#"<ListBox><ListBoxItem Content="One" /></ListBox>"#),
    ("ComboBoxItem", r#"<ComboBoxItem Content="One" />"#),
    ("ListViewHeaderItem", HEADER),
    ("Button", r#"<Button Content="One" />"#),
    ("RepeatButton", r#"<RepeatButton Content="One" />"#),
    ("CheckBox", r#"<CheckBox Content="One" />"#),
    ("RadioButton", r#"<RadioButton Content="One" />"#),
    ("ComboBox", r#"<ComboBox Width="200" />"#),
    ("ToggleSwitch", r#"<ToggleSwitch />"#),
    ("Slider", r#"<Slider Width="200" Value="50" HorizontalAlignment="Left" />"#),
    ("NavigationViewItem", r#"<NavigationViewItem Content="One" />"#),
    ("TabViewItem", r#"<TabViewItem Header="One" />"#),
    ("MenuFlyoutItem", r#"<MenuFlyoutItem Text="One" />"#),
    ("MenuFlyoutSubItem", r#"<MenuFlyoutSubItem Text="One" />"#),
    ("TextBox", r#"<TextBox Width="200" />"#),
    ("PasswordBox", r#"<PasswordBox Width="200" />"#),
];

/// A control on a page that pans, and a pointer.
struct PannedPage {
    host: HeadlessHost,
    viewer: Strong<DependencyObject>,
    control: Strong<DependencyObject>,
}

impl PannedPage {
    fn show(markup: &str) -> PannedPage {
        let mut host = window_of(300, 200);
        let viewer = uno_xaml::XamlReader::load(
            &format!(
                r#"<ScrollViewer xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" RequestedTheme="Light" Background="White"
                    VerticalScrollBarVisibility="Hidden"><StackPanel Background="White">{markup}<Border Height="1000" />
                </StackPanel></ScrollViewer>"#
            ),
            None,
        )
        .expect("XamlReader.Load");
        host.set_content(viewer.clone()).expect("content");
        host.pump_frames(60).expect("frames");
        let Value::Object(panel) = ContentControl::content(&viewer) else { panic!("no panel") };
        let control = uno_element::VisualTreeHelper::get_child(&panel, 0).expect("the control");
        PannedPage { host, viewer, control }
    }

    fn middle(&self) -> (f64, f64) {
        let size = UIElement::render_size(&self.control);
        (f64::from(size.width) / 2.0, f64::from(size.height) / 2.0)
    }

    fn touch(&mut self, kind: InputKind, x: f64, y: f64) {
        let now = DispatcherQueue::get_for_current_thread().and_then(|queue| queue.now_ns()).expect("time");
        let down = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        let is_down = matches!(kind, InputKind::PointerDown | InputKind::PointerMove);
        let event = InputEvent::new(kind, now)
            .with_pointer(1, PointerDeviceKind::Touch, x, y)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | if is_down { down } else { 0 });
        self.host.input(&event).expect("touch");
        self.host.pump_frames(12).expect("frames");
    }

    /// The finger on `x`, `y` is taken from the control: the page pans and comes back, or the system
    /// takes it away. Returns whether the page moved.
    fn take_finger(&mut self, x: f64, y: f64, pan: bool) -> bool {
        let mut moved = false;
        if pan {
            for step in 1..=4 {
                self.touch(InputKind::PointerMove, x, y - 10.0 * f64::from(step));
            }
            moved = ScrollViewer::vertical_offset(&self.viewer) > 0.0;
            self.touch(InputKind::PointerUp, x, y - 40.0);
            ScrollViewer::scroll_to_vertical_offset(&self.viewer, 0.0).expect("scroll back");
        } else {
            self.touch(InputKind::PointerCancel, x, y);
        }
        self.host.pump_frames(120).expect("frames");
        moved
    }
}

/// PointerInputProcessor.cpp:423-470: a pointer that is taken away raises PointerCaptureLost also
/// when nothing had captured it, and the controls end their look there.
#[test]
fn a_control_from_which_the_finger_is_taken_looks_at_rest() {
    for pan in [true, false] {
        let (mut same, mut stuck) = (Vec::new(), Vec::new());
        for (name, markup) in PRESSED_LOOKS {
            let mut page = PannedPage::show(markup);
            let (middle, y) = page.middle();
            // The switch is at the left.
            let x = if name == "ToggleSwitch" { 20.0 } else { middle };
            let before = page.host.pixels();
            page.touch(InputKind::PointerDown, x, y);
            if page.host.pixels() == before {
                same.push(name);
            }
            let moved = page.take_finger(x, y, pan);
            // A Slider keeps its finger.
            assert_eq!(moved, pan && name != "Slider", "{name}: the page pans");
            if page.host.pixels() != before {
                stuck.push(name);
            }
        }
        assert_eq!(same, [""; 0], "by a pan: {pan}: these do not change under a finger");
        // As in WinUI: these two end PointerOver at PointerExited only, which does not come (the Thumb
        // of the Slider, Thumb_Partial.cpp:232-250; CascadingMenuHelper.cpp:194-201).
        let as_upstream: &[&str] = if pan { &["MenuFlyoutSubItem"] } else { &["Slider", "MenuFlyoutSubItem"] };
        assert_eq!(stuck, as_upstream, "by a pan: {pan}: these do not go back to rest");
    }
}

/// The same for the items of the lists, of which ListView and GridView draw no Pressed: an item that
/// stays pressed is selected by any release over it, also of a mouse that was pressed elsewhere.
#[test]
fn an_item_from_which_the_finger_is_taken_is_not_pressed() {
    for (list, item) in [("ListView", "ListViewItem"), ("GridView", "GridViewItem"), ("ListBox", "ListBoxItem")] {
        for pan in [true, false] {
            let mut page = PannedPage::show(&format!(r#"<{list}><{item} Content="One" /></{list}>"#));
            let (_, y) = page.middle();
            page.touch(InputKind::PointerDown, 20.0, y);
            page.take_finger(20.0, y, pan);
            let mut mouse = page.host.mouse();
            mouse.press(&mut page.host, 20.0, 150.0).expect("press");
            mouse.move_to(&mut page.host, 20.0, y).expect("move");
            mouse.release(&mut page.host).expect("release");
            assert_eq!(Selector::selected_index(&page.control), -1, "{list}, by a pan: {pan}");

            // A tap and a click select it as before.
            page.touch(InputKind::PointerDown, 20.0, y);
            page.touch(InputKind::PointerUp, 20.0, y);
            assert_eq!(Selector::selected_index(&page.control), 0, "{list}, by a pan: {pan}: a tap");
            Selector::set_selected_index(&page.control, -1).expect("SelectedIndex");
            mouse.press(&mut page.host, 20.0, y).expect("press");
            mouse.release(&mut page.host).expect("release");
            assert_eq!(Selector::selected_index(&page.control), 0, "{list}, by a pan: {pan}: a click");
        }
    }
}

// ---- One swipe, one page (13-05) ----

/// The items panel of the FlipView: the one of the default style, which counts pixels, and an item
/// panel, which counts pages.
const FLIP_PANELS: [(&str, &str); 2] = [
    ("default style", ""),
    (
        "item panel",
        r#"<FlipView.ItemsPanel><ItemsPanelTemplate>
            <VirtualizingStackPanel AreScrollSnapPointsRegular="True" Orientation="Horizontal" />
        </ItemsPanelTemplate></FlipView.ItemsPanel>"#,
    ),
];

/// A swipe: its name, the way of the finger, the time between two moves in ms, and the pages that it
/// turns. The three touch tests of Given_FlipView.cs on pages three times as wide, and the fast swipe
/// past half a page. The first 10 px of a finger move nothing.
const SWIPES: [(&str, f64, f64, i32); 4] = [
    ("slow, short", 60.0, 500.0, 0),
    ("slow, past half", 210.0, 500.0, 1),
    ("fast, short", 60.0, 1.0, 1),
    ("fast, past half", 210.0, 1.0, 1),
];

/// Five pages of 300 px and one finger.
struct FlipPages {
    page: keyboard::Page,
}

impl FlipPages {
    fn new(panel: &str, size: &str, start: i32) -> FlipPages {
        let items: String = (0..5).map(|index| format!(r#"<FlipViewItem Content="{index}" />"#)).collect();
        let mut page = keyboard::Page::show(&format!(r#"<FlipView x:Name="List" {size}>{panel}{items}</FlipView>"#));
        page.horizontal = true;
        let mut pages = FlipPages { page };
        pages.go_to(start);
        pages
    }

    fn go_to(&mut self, index: i32) {
        Selector::set_selected_index(&self.page.list, index).expect("SelectedIndex");
        self.rest();
        keyboard::CHANGES.set(0);
    }

    fn rest(&mut self) {
        // The longest animated scroll takes 475 ms. The host is not idle then: the recogniser goes on
        // with its own coast after a fast swipe.
        self.page.host.pump_frames(60).expect("frames");
    }

    /// `finger.Drag(from, to, steps: 5, stepOffsetInMilliseconds)`, to the left with a `way` above 0.
    fn swipe(&mut self, way: f64, step_ms: f64, rest_ms: f64, frames: bool) -> f64 {
        let from = 150.0 + way / 2.0;
        let path: Vec<_> = (0..=5).map(|step| from - way * f64::from(step) / 5.0).collect();
        self.follow(&path, step_ms, rest_ms, frames)
    }

    /// The finger goes down at the first place of `path`, moves to the others, stands still for
    /// `rest_ms` and lifts. With `frames` each event gets its own frame. Returns the pages turned when
    /// it lifts.
    fn follow(&mut self, path: &[f64], step_ms: f64, rest_ms: f64, frames: bool) -> f64 {
        const FRAME_MS: f64 = 1000.0 / 60.0;
        let before = self.pages();
        // The input has the time of the host, which a coast runs on.
        let queue = DispatcherQueue::get_for_current_thread().expect("dispatcher");
        let mut time_ms = queue.now_ns().expect("time") as f64 / 1_000_000.0;
        let mut send = |pages: &mut FlipPages, kind, x, wait: f64| {
            time_ms += wait;
            if wait > FRAME_MS {
                pages.page.host.pump_frames((wait / FRAME_MS) as u32).expect("frames");
            }
            let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
            if kind != InputKind::PointerUp {
                flags |= UNO_INPUT_FLAG_IN_CONTACT;
            }
            let event = InputEvent::new(kind, (time_ms * 1_000_000.0) as u64)
                .with_pointer(1, PointerDeviceKind::Touch, x, 130.0)
                .with_flags(flags)
                .with_pressure(if kind == InputKind::PointerUp { 0.0 } else { 1.0 });
            pages.page.host.input(&event).expect("touch");
            if frames && kind != InputKind::PointerUp {
                pages.page.host.pump_frames(1).expect("frame");
            }
        };
        send(self, InputKind::PointerDown, path[0], 0.0);
        for x in &path[1..] {
            send(self, InputKind::PointerMove, *x, step_ms);
        }
        let released = self.pages() - before;
        send(self, InputKind::PointerUp, path[path.len() - 1], rest_ms);
        released
    }

    /// How far the FlipView has scrolled, in pages.
    fn pages(&self) -> f64 {
        let offset = self.page.offset();
        let panel = ItemsControl::items_panel_root(&self.page.list).expect("items panel");
        if panel.type_index().0 == uno_meta::tables::TYPE_VIRTUALIZINGSTACKPANEL {
            offset
        } else {
            offset / f64::from(UIElement::render_size(&self.page.list).width)
        }
    }

    /// One line of the table: what the FlipView does after `swipe`, and what it should do.
    fn row(&mut self, name: &str, expected: i32, swipe: impl FnOnce(&mut FlipPages) -> f64) -> (bool, String) {
        let before = Selector::selected_index(&self.page.list);
        keyboard::CHANGES.set(0);
        let released = swipe(self);
        self.rest();
        let index = Selector::selected_index(&self.page.list);
        let (offset, changes) = (self.pages(), keyboard::CHANGES.get());
        let left = ItemsControl::container_from_index(&self.page.list, index as u32)
            .map(|container| self.page.span(&container).0);
        let ok = index == expected
            && (offset - f64::from(expected)).abs() < 1e-6
            && left.is_some_and(|left| left.abs() < 0.01)
            && changes == u32::from(expected != before);
        let result = if ok { "ok " } else { "RED" };
        (ok, format!(
            "{result} {name}: from page {before}, let go after {released:.3}, stands at {offset}, page {index} \
             (expected {expected}), its left edge at {left:?}, {changes} changes"
        ))
    }
}

/// Prints the whole table, and fails with it when one line is wrong.
fn assert_rows(rows: &[(bool, String)]) {
    let table: Vec<_> = rows.iter().map(|(_, row)| row.as_str()).collect();
    println!("{}", table.join("\n"));
    assert!(rows.iter().all(|(ok, _)| *ok), "\n{}", table.join("\n"));
}

const FLIP_SIZE: &str = r#"Width="300" Height="200""#;

/// Every swipe of [`SWIPES`] with every panel, from page `start`, with a `way` of this sign.
fn swipes(start: i32, sign: i32, frames: bool) {
    let mut rows = Vec::new();
    for (panel, xaml) in FLIP_PANELS {
        for (name, way, step_ms, turned) in SWIPES {
            let mut pages = FlipPages::new(xaml, FLIP_SIZE, start);
            let expected = (start + sign * turned).clamp(0, 4);
            rows.push(pages.row(&format!("{panel}, {name}"), expected, |pages| {
                pages.swipe(way * f64::from(sign), step_ms, 0.0, frames)
            }));
        }
    }
    assert_rows(&rows);
}

/// Three pages follow, so the end of the pages does not hide a swipe that goes too far.
#[test]
fn one_swipe_flips_one_page() {
    swipes(1, 1, true);
}

#[test]
fn one_swipe_back_flips_one_page() {
    swipes(3, -1, true);
}

#[test]
fn a_swipe_beyond_the_first_or_the_last_page_turns_none() {
    swipes(4, 1, true);
    swipes(0, -1, true);
}

#[test]
fn a_swipe_without_a_layout_flips_one_page() {
    swipes(1, 1, false);
    swipes(3, -1, false);
}

#[test]
fn three_fast_swipes_flip_three_pages() {
    let mut rows = Vec::new();
    for (panel, xaml) in FLIP_PANELS {
        for (name, way) in [("short", 60.0), ("past half", 210.0)] {
            let mut pages = FlipPages::new(xaml, FLIP_SIZE, 1);
            for expected in 2..=4 {
                rows.push(pages.row(&format!("{panel}, {name}"), expected, |pages| pages.swipe(way, 1.0, 0.0, true)));
            }
        }
    }
    assert_rows(&rows);
}

/// The finger goes past half of the next page and flicks back: the page it came from is the next one in
/// that direction, not the one before it.
#[test]
fn a_flick_back_after_half_a_page_turns_none() {
    let mut rows = Vec::new();
    for (panel, xaml) in FLIP_PANELS {
        for (name, path) in [
            ("forwards and back", [290.0, 200.0, 100.0, 50.0, 110.0, 170.0]),
            ("backwards and forth", [10.0, 100.0, 200.0, 250.0, 190.0, 130.0]),
        ] {
            for frames in [true, false] {
                let mut pages = FlipPages::new(xaml, FLIP_SIZE, 2);
                rows.push(pages.row(&format!("{panel}, {name}, frames {frames}"), 2, |pages| {
                    pages.follow(&path, 40.0, 0.0, frames)
                }));
            }
        }
    }
    assert_rows(&rows);
}

/// The finger moves fast, stands still for half a second and lifts: the nearest page counts.
#[test]
fn a_finger_that_rests_goes_to_the_nearest_page() {
    let mut rows = Vec::new();
    for (panel, xaml) in FLIP_PANELS {
        for (way, expected) in [(60.0, 2), (210.0, 3), (-60.0, 2), (-210.0, 1)] {
            let mut pages = FlipPages::new(xaml, FLIP_SIZE, 2);
            rows.push(pages.row(&format!("{panel}, {way} px"), expected, |pages| pages.swipe(way, 1.0, 500.0, true)));
        }
    }
    assert_rows(&rows);
}

// ---- The events of a swipe (13-07) ----

#[path = "../../uno-element/tests/support/view_events.rs"]
mod view_events;

/// FlipView takes each final ViewChanged for the end of a swipe, so there is one, on the page, and
/// Completed comes after it while the page has just come to its place.
#[test]
fn one_swipe_changes_the_selection_once() {
    for (panel, xaml) in FLIP_PANELS {
        for (name, way, step_ms, turned) in SWIPES {
            for frames in [true, false] {
                let what = format!("{panel}, {name}, frames {frames}");
                let mut pages = FlipPages::new(xaml, FLIP_SIZE, 1);
                let viewer = pages.page.viewer();
                view_events::watch(&viewer);
                keyboard::CHANGES.set(0);
                pages.swipe(way, step_ms, 0.0, frames);
                // The longest animated scroll takes 475 ms.
                pages.page.host.pump_frames(30).expect("frames");
                let events = view_events::order(&view_events::take(&viewer));
                let once = if frames { events.clone() } else { view_events::coalesced(&events) };
                assert!(view_events::is_one_gesture(&once), "{what}: {events}");
                assert!(!ScrollViewer::is_in_manipulation(&viewer), "{what}: the page stands");
                assert_eq!(pages.pages(), f64::from(1 + turned), "{what}");
                assert_eq!(Selector::selected_index(&pages.page.list), 1 + turned, "{what}");
                assert_eq!(keyboard::CHANGES.get(), turned as u32, "{what}: SelectionChanged");
                for _ in 0..2 {
                    UIElement::invalidate_measure(&viewer);
                    pages.rest();
                }
                assert_eq!(view_events::order(&view_events::take(&viewer)), "", "{what}: nothing follows");
                assert_eq!(keyboard::CHANGES.get(), turned as u32, "{what}: SelectionChanged later");
            }
        }
    }
}

/// Uno's overlay keeps a StackPanel in the default style.
#[test]
fn the_default_flip_view_has_a_stack_panel() {
    let pages = FlipPages::new("", FLIP_SIZE, 0);
    let panel = ItemsControl::items_panel_root(&pages.page.list).expect("items panel");
    assert_eq!(panel.type_index().0, uno_meta::tables::TYPE_STACKPANEL);
}

/// Given_FlipView.StackPanelItemsPanel_13944.cs, When_FlipView_Has_StackPanel_ItemsPanel_13944.
#[test]
fn when_flip_view_has_stack_panel_items_panel_13944() {
    let items: String = (0..3)
        .map(|index| {
            format!(
                r#"<FlipViewItem><Border Background="LightBlue" Height="500"><TextBlock Text="Item {index}" /></Border></FlipViewItem>"#
            )
        })
        .collect();
    let root = uno_xaml::XamlReader::load(
        &format!(
            r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
                <FlipView HorizontalAlignment="Stretch" VerticalAlignment="Top">
                    <FlipView.ItemsPanel><ItemsPanelTemplate><StackPanel Orientation="Horizontal" /></ItemsPanelTemplate></FlipView.ItemsPanel>
                    {items}
                </FlipView></StackPanel>"#
        ),
        None,
    )
    .expect("XamlReader.Load");
    let mut host = window_of(800, 700);
    host.set_content(root.clone()).expect("StackPanel");
    host.run_until_idle().expect("settles");
    let children = Panel::children(&root).expect("Children");
    let Value::Object(flip) = UIElementCollection::get_at(&children, 0).expect("FlipView") else {
        panic!("no FlipView");
    };
    assert!(uno_element::is_live(&flip), "FlipView should load when its ItemsPanel is a StackPanel.");
    let height = UIElement::render_size(&flip).height;
    assert!(height > 0.0, "FlipView should auto-size to its content height (Item Border Height=500). Actual={height}");
}

/// Keys in a list between two Buttons: Tab keeps the selection and lands on the selected item, the
/// arrow keys go on from there (261228-g46), and Home and End reach every item of a long list
/// (261228-k83).
mod keyboard {
    use super::*;
    use std::cell::Cell;
    use std::ffi::c_void;
    use uno_element::keyboard::{VIRTUAL_KEY_MODIFIER_CONTROL as CTRL, VIRTUAL_KEY_MODIFIER_SHIFT as SHIFT};
    use uno_element::scrolling::ScrollViewer;
    use uno_element::selectors::selector::selected_indices;
    use uno_element::{EventIndex, FocusManager, FrameworkElement, RoutedEventArgs, VisualTreeHelper};
    use uno_host::input_event::{InputEvent, InputKind};
    use uno_meta::tables::EVENT_SELECTOR_SELECTIONCHANGED;

    const VK_TAB: u32 = 9;
    const VK_PAGE_UP: u32 = 33;
    const VK_PAGE_DOWN: u32 = 34;
    const VK_END: u32 = 35;
    const VK_HOME: u32 = 36;
    const VK_LEFT: u32 = 37;
    const VK_UP: u32 = 38;
    const VK_RIGHT: u32 = 39;
    const VK_DOWN: u32 = 40;
    const LISTS: [&str; 3] = ["ListBox", "ListView", "GridView"];

    /// `count` items of a `kind` list with texts of different widths: containers written in XAML,
    /// or strings.
    fn items(kind: &str, count: usize, own: bool) -> String {
        (0..count)
            .map(|index| {
                let text = format!("{index} {}", "x".repeat(index * 5 % 7));
                if own { format!(r#"<{kind}Item Content="{text}" />"#) } else { format!("<x:String>{text}</x:String>") }
            })
            .collect()
    }

    /// [`items`] with numbers as texts: each line of a GridView then has the same number of items.
    fn numbers(kind: &str, count: usize, own: bool) -> String {
        (0..count)
            .map(|index| {
                if own { format!(r#"<{kind}Item Content="{index}" />"#) } else { format!("<x:String>{index}</x:String>") }
            })
            .collect()
    }

    /// Every list with containers of its own and with data items.
    fn each_list(mut test: impl FnMut(&str, bool)) {
        for kind in LISTS {
            for own in [true, false] {
                test(kind, own);
            }
        }
    }

    thread_local! {
        pub(super) static CHANGES: Cell<u32> = const { Cell::new(0) };
    }

    extern "C" fn count_change(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        CHANGES.set(CHANGES.get() + 1);
    }

    pub(super) struct Page {
        pub(super) host: HeadlessHost,
        root: Strong<DependencyObject>,
        pub(super) list: Strong<DependencyObject>,
        pub(super) horizontal: bool,
    }

    impl Page {
        /// A `kind` list of `count` items, 120 wide and 300 high, between two Buttons, with the
        /// focus on the first one.
        fn new(kind: &str, count: usize, attributes: &str, properties: &str) -> Page {
            let items: String = (0..count).map(|index| format!(r#"<{kind}Item Content="{index}" />"#)).collect();
            Page::with_items(kind, &items, attributes, properties)
        }

        /// [`Page::new`] with the given `items`.
        fn with_items(kind: &str, items: &str, attributes: &str, properties: &str) -> Page {
            Page::show(&format!(
                r#"<{kind} x:Name="List" Width="120" Height="300" {attributes}>{properties}{items}</{kind}>"#
            ))
        }

        /// A `kind` list that scrolls horizontally, 300 wide and 110 high.
        fn horizontal(kind: &str, items: &str, attributes: &str) -> Page {
            let panel = match kind {
                "ListBox" => r#"<VirtualizingStackPanel Orientation="Horizontal" />"#,
                "ListView" => r#"<ItemsStackPanel Orientation="Horizontal" />"#,
                _ => r#"<ItemsWrapGrid Orientation="Vertical" />"#,
            };
            let mut page = Page::show(&format!(
                r#"<{kind} x:Name="List" Width="300" Height="110" {attributes}
                    ScrollViewer.HorizontalScrollMode="Enabled" ScrollViewer.HorizontalScrollBarVisibility="Auto"
                    ScrollViewer.VerticalScrollMode="Disabled" ScrollViewer.VerticalScrollBarVisibility="Disabled">
                    <{kind}.ItemsPanel><ItemsPanelTemplate>{panel}</ItemsPanelTemplate></{kind}.ItemsPanel>{items}</{kind}>"#
            ));
            page.horizontal = true;
            page
        }

        /// `list` between two Buttons, with the focus on the first one. The element with the name
        /// List is the list.
        pub(super) fn show(list: &str) -> Page {
            let root = uno_xaml::XamlReader::load(
                &format!(
                    r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
                        <Button x:Name="Before" Content="Before" />
                        {list}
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
            Page { host, root, list, horizontal: false }
        }

        fn press(&mut self, key: u32, modifiers: u32) {
            for kind in [InputKind::KeyDown, InputKind::KeyUp] {
                let event = InputEvent::new(kind, 1_000_000).with_key(key, 0, 1).with_modifiers(modifiers);
                self.host.input(&event).expect("key");
            }
            self.settle();
        }

        fn focused(&self) -> Strong<DependencyObject> {
            FocusManager::get_focused_element(&self.host.content_root().xaml_root()).expect("focus")
        }

        fn focus_is_on(&self, name: &str) -> bool {
            self.focused().ptr_eq(&self.named(name))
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

        fn settle(&mut self) {
            self.host.run_until_idle().expect("settles");
        }

        fn named(&self, name: &str) -> Strong<DependencyObject> {
            FrameworkElement::find_name(&self.root, name).expect(name)
        }

        /// The ScrollViewer in the template of the list, for a ComboBox the one in its popup.
        pub(super) fn viewer(&self) -> Strong<DependencyObject> {
            fn find(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
                if element.type_index() == uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_SCROLLVIEWER) {
                    return Some(element.clone());
                }
                (0..VisualTreeHelper::get_children_count(element))
                    .find_map(|index| find(&VisualTreeHelper::get_child(element, index as i32)?))
            }
            // The items of a ComboBox are in the popup, not below the ComboBox.
            let ancestor = || {
                let mut current = self.focused();
                while current.type_index().0 != uno_meta::tables::TYPE_SCROLLVIEWER {
                    current = VisualTreeHelper::get_parent(&current)?;
                }
                Some(current)
            };
            find(&self.list).or_else(ancestor).expect("ScrollViewer")
        }

        pub(super) fn offset(&self) -> f64 {
            let viewer = self.viewer();
            if self.horizontal { ScrollViewer::horizontal_offset(&viewer) } else { ScrollViewer::vertical_offset(&viewer) }
        }

        fn scroll_to(&mut self, offset: f64) {
            let viewer = self.viewer();
            let (x, y) = if self.horizontal { (Some(offset), None) } else { (None, Some(offset)) };
            ScrollViewer::change_view_with_animation(&viewer, x, y, None, true).expect("ChangeView");
            self.settle();
        }

        /// How much of the scrolling axis the list shows.
        fn viewport(&self) -> f64 {
            let size = UIElement::render_size(&ScrollViewer::presenter(&self.viewer()).expect("presenter"));
            f64::from(if self.horizontal { size.width } else { size.height })
        }

        /// The edges of `item` in the viewport, along the scrolling axis.
        pub(super) fn span(&self, item: &Strong<DependencyObject>) -> (f64, f64) {
            let presenter = ScrollViewer::presenter(&self.viewer()).expect("presenter");
            let position = UIElement::transform_to_visual(item, Some(&presenter));
            let size = UIElement::render_size(item);
            if self.horizontal {
                (position.offset_x, position.offset_x + f64::from(size.width))
            } else {
                (position.offset_y, position.offset_y + f64::from(size.height))
            }
        }

        fn container(&self, index: i32) -> Strong<DependencyObject> {
            ItemsControl::container_from_index(&self.list, index as u32).expect("container")
        }

        /// What is wrong with the item at `index`, empty when its container shows this item and is
        /// wholly in the viewport.
        fn trouble_with(&self, index: i32) -> String {
            let Some(container) = ItemsControl::container_from_index(&self.list, index as u32) else {
                return format!("item {index} has no container");
            };
            let item = ItemCollection::get_at(&ItemsControl::items(&self.list), index as u32).expect("item");
            let own = matches!(&item, Value::Object(item) if item.ptr_eq(&container));
            if !own && ContentControl::content(&container) != item {
                return format!("the container of {index} shows {:?}", ContentControl::content(&container));
            }
            let (start, end) = self.span(&container);
            if start < -0.5 || end > self.viewport() + 0.5 {
                return format!("item {index} is at {start}..{end} of {}", self.viewport());
            }
            String::new()
        }

        /// What is wrong with the item that has the focus, empty when it is the container of its
        /// index, shows its item and is in view.
        fn trouble(&self) -> String {
            let index = self.state().1;
            if index < 0 {
                return "no item has the focus".into();
            }
            if ItemsControl::container_from_index(&self.list, index as u32).is_none_or(|c| !c.ptr_eq(&self.focused())) {
                return format!("the focus is not on the container of {index}");
            }
            self.trouble_with(index)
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

    #[test]
    fn home_and_end_reach_the_ends_of_a_long_list() {
        each_list(|kind, own| {
            for horizontal in [false, true] {
                let mut page = if horizontal {
                    Page::horizontal(kind, &items(kind, 200, own), "")
                } else {
                    Page::with_items(kind, &items(kind, 200, own), "", "")
                };
                let case = format!("{kind}, own containers {own}, horizontal {horizontal}");
                page.press(VK_TAB, 0);
                for (key, target) in [(VK_END, 199), (VK_HOME, 0), (VK_END, 199)] {
                    page.press(key, 0);
                    assert_eq!((page.state(), page.trouble()), ((target, target), String::new()), "{case} key {key}");
                }
            }
        });
    }

    #[test]
    fn ctrl_home_and_end_move_only_the_focus() {
        each_list(|kind, own| {
            let mut page = Page::with_items(kind, &items(kind, 60, own), r#"SelectedIndex="3""#, "");
            page.press(VK_TAB, 0);
            for (key, target) in [(VK_END, 59), (VK_HOME, 0)] {
                page.press(key, CTRL);
                assert_eq!((page.state(), page.trouble()), ((3, target), String::new()), "{kind} {own} Ctrl+{key}");
            }
            assert_eq!(CHANGES.get(), 0, "{kind} {own}: Ctrl changes no selection");
        });
    }

    #[test]
    fn end_selects_nothing_in_the_modes_none_and_multiple() {
        each_list(|kind, own| {
            let items = items(kind, 60, own);
            for mode in ["None", "Multiple"] {
                if (kind, mode) == ("ListBox", "None") {
                    continue;
                }
                let mut page = Page::with_items(kind, &items, &format!(r#"SelectionMode="{mode}""#), "");
                page.press(VK_TAB, 0);
                page.press(VK_END, 0);
                assert_eq!((page.state(), page.trouble()), ((-1, 59), String::new()), "{kind} {own} {mode}");
            }
        });
    }

    #[test]
    fn shift_end_selects_the_range() {
        each_list(|kind, own| {
            let mut page = Page::with_items(kind, &items(kind, 60, own), r#"SelectionMode="Extended" SelectedIndex="6""#, "");
            page.press(VK_TAB, 0);
            page.press(VK_END, SHIFT);
            assert_eq!((page.state(), page.trouble()), ((6, 59), String::new()), "{kind} {own} Shift+End");
            assert_eq!(selected_indices(&page.list), (6..60).collect::<Vec<_>>(), "{kind} {own} Shift+End");
        });
    }

    #[test]
    fn home_and_end_when_the_ends_are_disabled() {
        for kind in LISTS {
            let items: String = (0..60)
                .map(|index| format!(r#"<{kind}Item Content="{index}" IsEnabled="{}" />"#, !matches!(index, 0 | 59)))
                .collect();
            let mut page = Page::with_items(kind, &items, r#"SelectedIndex="5""#, "");
            page.press(VK_TAB, 0);
            if kind == "ListBox" {
                // `ListBox::OnKeyDown` does not look at the item (ListBox_Partial.cpp:340-360): it is
                // selected and shown, and the focus stays.
                let focused = page.focused();
                for (key, target) in [(VK_END, 59), (VK_HOME, 0)] {
                    page.press(key, 0);
                    assert_eq!((Selector::selected_index(&page.list), page.trouble_with(target)), (target, String::new()));
                    assert!(page.focused().ptr_eq(&focused), "a disabled item takes no focus");
                }
            } else {
                for (key, target) in [(VK_END, 58), (VK_HOME, 1)] {
                    page.press(key, 0);
                    assert_eq!((page.state(), page.trouble()), ((target, target), String::new()), "{kind} key {key}");
                }
            }
        }
    }

    #[test]
    fn home_and_end_in_an_empty_list() {
        for kind in LISTS {
            let mut page = Page::new(kind, 0, r#"IsTabStop="True""#, "");
            page.press(VK_TAB, 0);
            assert!(page.focus_is_on("List"), "{kind}");
            for key in [VK_END, VK_HOME] {
                page.press(key, 0);
                assert!(page.focus_is_on("List"), "{kind} key {key}");
                assert_eq!((page.state().0, CHANGES.get()), (-1, 0), "{kind} key {key}");
            }
        }
    }

    #[test]
    fn end_goes_on_to_an_outer_scroll_viewer() {
        for kind in LISTS {
            // With a height the list scrolls itself; without one it shows all its items.
            for height in [r#"Height="150""#, ""] {
                let mut page = Page::show(&format!(
                    r#"<ScrollViewer x:Name="Outer" Height="200"><StackPanel>
                        <{kind} x:Name="List" Width="120" {height}>{}</{kind}><Border Height="600" /></StackPanel></ScrollViewer>"#,
                    items(kind, 30, true)
                ));
                let outer = page.named("Outer");
                page.press(VK_TAB, 0);
                page.press(VK_END, 0);
                assert_eq!(page.state(), (29, 29), "{kind} {height}");
                let before = ScrollViewer::vertical_offset(&outer);
                page.press(VK_END, 0);
                assert_eq!(page.state(), (29, 29), "{kind} {height}");
                let end = ScrollViewer::scrollable_height(&outer);
                assert!(before < end, "{kind} {height}: there is room below the list");
                assert_eq!(ScrollViewer::vertical_offset(&outer), end, "{kind} {height}: the key goes on");
            }
        }
    }

    #[test]
    fn a_list_box_as_the_content_of_an_outer_scroll_viewer() {
        let mut page = Page::show(&format!(
            r#"<ScrollViewer x:Name="Outer" Height="200"><ListBox x:Name="List" Width="120">{}</ListBox></ScrollViewer>"#,
            items("ListBox", 30, true)
        ));
        let outer = page.named("Outer");
        assert!(ScrollViewer::scrollable_height(&outer) > 600.0, "the outer one scrolls by pixels, over all the items");
        page.press(VK_TAB, 0);
        page.press(VK_END, 0);
        assert_eq!(page.state(), (29, 29));
        let end = ScrollViewer::scrollable_height(&outer);
        assert!((ScrollViewer::vertical_offset(&outer) - end).abs() < 12.0, "the outer one shows the focused item");
        page.press(VK_END, 0);
        assert_eq!(ScrollViewer::vertical_offset(&outer), end, "the list cannot move, the key goes on");
    }

    #[test]
    fn end_with_the_focus_in_the_header_only_scrolls() {
        for kind in ["ListView", "GridView"] {
            let mut page = Page::new(
                kind,
                60,
                r#"SelectedIndex="3""#,
                &format!(r#"<{kind}.Header><Button x:Name="Header" Content="Header" /></{kind}.Header>"#),
            );
            page.press(VK_TAB, 0);
            assert!(page.focus_is_on("Header"), "{kind}");
            page.press(VK_END, 0);
            assert!(page.focus_is_on("Header"), "{kind}: the focus stays");
            assert_eq!((page.state().0, CHANGES.get()), (3, 0), "{kind}: the selection stays");
            assert_eq!(page.offset(), ScrollViewer::scrollable_height(&page.viewer()), "{kind}");
            page.press(VK_HOME, 0);
            assert_eq!(page.offset(), 0.0, "{kind}");
        }
    }

    #[test]
    fn a_scrolled_list_box_draws_its_items() {
        for own in [true, false] {
            let mut page = Page::with_items("ListBox", &items("ListBox", 200, own), "", "");
            page.scroll_to(50.0);
            assert_eq!(page.offset(), 50.0);
            let position = UIElement::transform_to_visual(&page.list, None);
            let frame = page.host.pixels();
            let (left, top) = (position.offset_x as usize, position.offset_y as usize);
            let background = pixel(&frame, 300, left + 110, top + 10);
            let drawn = (top + 5..top + 295)
                .flat_map(|y| (left + 5..left + 90).map(move |x| (x, y)))
                .filter(|(x, y)| pixel(&frame, 300, *x, *y) != background)
                .count();
            assert!(drawn > 200, "own {own}: the text of the items has {drawn} pixels");
            assert_eq!(page.trouble_with(50), "", "own {own}");
            assert_eq!(page.span(&page.container(50)).0.round(), 0.0, "own {own}: item 50 is at the top");
        }
    }

    #[test]
    fn the_selection_stays_when_its_container_is_used_again() {
        each_list(|kind, own| {
            let mut page = Page::with_items(kind, &items(kind, 200, own), r#"SelectedIndex="3""#, "");
            page.scroll_to(if kind == "ListBox" { 125.0 } else { 5000.0 });
            assert_eq!(selected_indices(&page.list), vec![3], "{kind} {own} away");
            page.scroll_to(0.0);
            assert_eq!(selected_indices(&page.list), vec![3], "{kind} {own} back");
            let shown = page.container(3).get_value(PropertyIndex(uno_meta::tables::PROP_SELECTORITEM_ISSELECTED));
            assert_eq!(shown, Value::Bool(true), "{kind} {own}: the item shows its selection");
            assert_eq!(CHANGES.get(), 0, "{kind} {own}: no SelectionChanged");
        });
    }

    #[test]
    fn items_that_change_under_the_focus() {
        each_list(|kind, own| {
            // Containers of its own take seconds to load, so they get only one of the changes.
            for change in if own { &["remove"][..] } else { &["remove", "insert", "clear"] } {
                let mut page = Page::with_items(kind, &items(kind, 100, own), r#"SelectedIndex="50""#, "");
                page.press(VK_TAB, 0);
                assert_eq!((page.state(), page.trouble()), ((50, 50), String::new()), "{kind} {own}");
                let values = ItemsControl::items(&page.list);
                match *change {
                    "remove" => ItemCollection::remove_at(&values, 50).expect("remove"),
                    "insert" => ItemCollection::insert_at(&values, 0, Value::Str("new".into())).expect("insert"),
                    _ => ItemCollection::clear(&values),
                }
                page.settle();
                let count = ItemCollection::size(&values) as i32;
                for key in [VK_END, VK_HOME, VK_DOWN] {
                    page.press(key, 0);
                    assert!(Selector::selected_index(&page.list) < count, "{kind} {own} {change} key {key}");
                }
            }
        });
    }

    #[test]
    fn a_selection_by_code_is_brought_into_view_while_the_list_has_the_focus() {
        each_list(|kind, own| {
            let mut page = Page::with_items(kind, &items(kind, 200, own), "", "");
            page.press(VK_TAB, 0);
            Selector::set_selected_index(&page.list, 100).expect("SelectedIndex");
            page.settle();
            assert_eq!((page.state(), page.trouble()), ((100, 100), String::new()), "{kind} {own}");

            page.press(VK_TAB, 0);
            assert!(page.focus_is_on("After"), "{kind} {own}");
            page.scroll_to(0.0);
            assert_eq!(page.offset(), 0.0, "{kind} {own}");
            page.press(VK_TAB, SHIFT);
            assert_eq!((page.state(), page.trouble()), ((100, 100), String::new()), "{kind} {own} Shift+Tab");
        });
    }

    #[test]
    fn tab_brings_a_selected_item_into_view() {
        each_list(|kind, own| {
            let mut page = Page::with_items(kind, &items(kind, 100, own), "", "");
            Selector::set_selected_index(&page.list, 50).expect("SelectedIndex");
            page.settle();
            assert_eq!(page.offset(), 0.0, "{kind} {own}: without the focus nothing scrolls");
            page.press(VK_TAB, 0);
            assert_eq!((page.state(), page.trouble()), ((50, 50), String::new()), "{kind} {own}");
        });
    }

    #[test]
    fn a_click_on_the_item_that_the_edge_cuts() {
        for own in [true, false] {
            let mut page = Page::with_items("ListBox", &items("ListBox", 200, own), "", "");
            let viewport = page.viewport();
            let cut = (0..200)
                .find(|index| page.span(&page.container(*index)).1 > viewport + 0.5)
                .expect("an item at the edge");
            let (start, _) = page.span(&page.container(cut));
            let presenter = ScrollViewer::presenter(&page.viewer()).expect("presenter");
            let position = UIElement::transform_to_visual(&presenter, None);
            let y = position.offset_y + (start + viewport) / 2.0;
            page.host.mouse().tap(&mut page.host, position.offset_x + 20.0, y).expect("tap");
            page.settle();
            assert_eq!((page.state(), page.trouble()), ((cut, cut), String::new()), "own {own}");
            page.press(VK_DOWN, 0);
            assert_eq!((page.state(), page.trouble()), ((cut + 1, cut + 1), String::new()), "own {own} Down");
        }
    }

    #[test]
    fn list_box_scroll_into_view_reaches_an_item_without_a_container() {
        for own in [true, false] {
            let mut page = Page::with_items("ListBox", &items("ListBox", 200, own), "", "");
            let item = ItemCollection::get_at(&ItemsControl::items(&page.list), 100).expect("item");
            ListBox::scroll_into_view(&page.list, item);
            page.settle();
            assert_eq!(page.trouble_with(100), "", "own {own}");
            assert!(page.focus_is_on("Before"), "own {own}: the focus stays");
        }
    }

    #[test]
    fn a_flip_view_with_a_virtualizing_panel_shows_the_selected_page() {
        for vertical in [true, false] {
            let panel = if vertical {
                r#"<FlipView.ItemsPanel><ItemsPanelTemplate><VirtualizingStackPanel /></ItemsPanelTemplate></FlipView.ItemsPanel>"#
            } else {
                ""
            };
            let mut page = Page::new("FlipView", 8, "", panel);
            page.horizontal = !vertical;
            page.press(VK_TAB, 0);
            for (key, target) in [(VK_DOWN, 1), (VK_END, 7), (VK_HOME, 0), (VK_DOWN, 1)] {
                page.press(key, 0);
                // The focus goes only to a page that has a container (`SetFocusedItem` without
                // scrolling, FlipViewItem_Partial.cpp:232).
                assert_eq!(page.state().0, target, "vertical {vertical} key {key}");
                assert_eq!(page.span(&page.container(target)).0, 0.0, "vertical {vertical}: page {target} is shown");
            }
        }
    }

    /// What the page keys do in a list of equal lines: `line` long, `columns` items in each, of
    /// which `viewport` is shown from `offset` on. A ListBox stays on the page that it scrolled to;
    /// the other panels scroll back first and then only as far as the target needs.
    struct Paging {
        line: f64,
        columns: i32,
        viewport: f64,
        offset: f64,
        stays: bool,
    }

    impl Paging {
        fn of(page: &Page, kind: &str) -> Paging {
            let (start, _) = page.span(&page.container(0));
            let next = if kind == "GridView" { 3 } else { 1 };
            let line = page.span(&page.container(next)).0 - start;
            Paging { line, columns: next, viewport: page.viewport(), offset: 0.0, stays: kind == "ListBox" }
        }

        fn press(&mut self, forward: bool, from: i32, last: i32) -> i32 {
            let max = (f64::from(last / self.columns + 1) * self.line - self.viewport).max(0.0);
            let edge = |offset: f64| {
                if forward {
                    ((offset + self.viewport + 0.5) / self.line).floor() as i32 * self.columns - 1
                } else {
                    ((offset - 0.5) / self.line).ceil() as i32 * self.columns
                }
                .clamp(0, last)
            };
            let mut target = edge(self.offset);
            if target == from {
                let page = (self.offset + if forward { self.viewport } else { -self.viewport }).clamp(0.0, max);
                target = edge(page);
                if self.stays {
                    self.offset = page;
                }
            }
            let start = f64::from(target / self.columns) * self.line;
            self.offset = self.offset.max(start + self.line - self.viewport).min(start).clamp(0.0, max);
            target
        }
    }

    #[test]
    fn page_keys_move_by_what_the_list_shows() {
        each_list(|kind, own| {
            // Three columns in the GridView.
            let items = numbers(kind, 200, own);
            let mut page = Page::show(&format!(
                r#"<{kind} x:Name="List" Width="150" Height="300">{items}</{kind}>"#
            ));
            page.press(VK_TAB, 0);
            page.press(VK_HOME, 0);
            let mut expected = Paging::of(&page, kind);
            let mut seen = Vec::new();
            let mut at = 0;
            for key in [VK_PAGE_DOWN, VK_PAGE_DOWN, VK_PAGE_DOWN, VK_PAGE_UP, VK_PAGE_UP, VK_PAGE_UP] {
                at = expected.press(key == VK_PAGE_DOWN, at, 199);
                page.press(key, 0);
                assert_eq!((page.state(), page.trouble()), ((at, at), String::new()), "{kind} {own} key {key} after {seen:?}");
                seen.push(at);
            }
            let pinned = match kind {
                "ListBox" => [6, 13, 20, 15, 8, 0],
                "ListView" => [6, 14, 21, 15, 7, 0],
                _ => [17, 35, 53, 36, 18, 0],
            };
            assert_eq!(seen, pinned, "{kind} {own}");

            page.press(VK_END, 0);
            let mut before = 199;
            for key in [VK_PAGE_UP, VK_PAGE_UP, VK_PAGE_DOWN, VK_PAGE_DOWN, VK_PAGE_DOWN] {
                page.press(key, 0);
                let (selected, focused) = page.state();
                assert_eq!((selected, page.trouble()), (focused, String::new()), "{kind} {own} key {key} from {before}");
                assert!(if key == VK_PAGE_UP { focused < before } else { focused >= before }, "{kind} {own} {before} {focused}");
                before = focused;
                if kind == "ListView" {
                    assert!([193, 185, 191, 199].contains(&focused), "{kind} {own}: {focused}");
                }
            }
            assert_eq!(before, 199, "{kind} {own}");
        });
    }

    #[test]
    fn page_keys_in_a_horizontal_list() {
        each_list(|kind, own| {
            let mut page = Page::horizontal(kind, &items(kind, 60, own), "");
            page.press(VK_TAB, 0);
            for key in [VK_PAGE_DOWN, VK_PAGE_UP] {
                let (mut before, end) = if key == VK_PAGE_DOWN { (0, 59) } else { (59, 0) };
                let mut presses = 0;
                while before != end {
                    let shown = page.end_of_page(key == VK_PAGE_DOWN);
                    page.press(key, 0);
                    let at = page.state().1;
                    assert!(shown == before || shown == at, "{kind} {own} key {key}: {at} of a page to {shown}");
                    let moved = if key == VK_PAGE_DOWN { at - before } else { before - at };
                    assert!((1..30).contains(&moved), "{kind} {own} key {key}: from {before} to {at}");
                    assert_eq!((page.state(), page.trouble()), ((at, at), String::new()), "{kind} {own} key {key}");
                    before = at;
                    presses += 1;
                }
                assert!((3..=20).contains(&presses), "{kind} {own} key {key}: {presses} pages");
            }
        });
    }

    #[test]
    fn page_keys_follow_the_selection_rules() {
        each_list(|kind, own| {
            let items = items(kind, 60, own);
            let mut page = Page::with_items(kind, &items, r#"SelectedIndex="0""#, "");
            page.press(VK_TAB, 0);
            let shown = page.end_of_page(true);
            page.press(VK_PAGE_DOWN, CTRL);
            assert_eq!((page.state(), page.trouble()), ((0, shown), String::new()), "{kind} {own} Ctrl+PageDown");
            assert_eq!(CHANGES.get(), 0, "{kind} {own}");

            let mut page = Page::with_items(kind, &items, r#"SelectionMode="Extended" SelectedIndex="6""#, "");
            page.press(VK_TAB, 0);
            page.press(VK_PAGE_DOWN, SHIFT);
            page.press(VK_PAGE_DOWN, SHIFT);
            let focused = page.state().1 as usize;
            assert!(focused > 13, "{kind} {own}: {focused}");
            assert_eq!(selected_indices(&page.list), (6..=focused).collect::<Vec<_>>(), "{kind} {own} Shift+PageDown");
            page.press(VK_PAGE_UP, CTRL | SHIFT);
            let back = page.state().1 as usize;
            assert!(back < focused, "{kind} {own}: {back}");
            assert_eq!(page.trouble(), "", "{kind} {own}");
            let all = (back.min(6)..=focused).collect::<Vec<_>>();
            assert_eq!(selected_indices(&page.list), all, "{kind} {own}: Ctrl+Shift keeps the old range");
        });
    }

    #[test]
    fn page_keys_pass_over_disabled_items() {
        for kind in ["ListView", "GridView"] {
            // The first page ends in the disabled items; behind item 40 all are disabled.
            let items: String = (0..60)
                .map(|index| format!(r#"<{kind}Item Content="{index}" IsEnabled="{}" />"#, !matches!(index, 5..=16 | 41..)))
                .collect();
            let mut page = Page::with_items(kind, &items, r#"SelectedIndex="0""#, "");
            page.press(VK_TAB, 0);
            page.press(VK_PAGE_DOWN, 0);
            let (selected, focused) = page.state();
            assert_eq!((selected, page.trouble()), (focused, String::new()), "{kind}");
            assert!((17..=40).contains(&focused), "{kind}: {focused}");

            Selector::set_selected_index(&page.list, 40).expect("SelectedIndex");
            page.settle();
            assert_eq!(page.state(), (40, 40), "{kind}");
            CHANGES.set(0);
            page.press(VK_PAGE_DOWN, 0);
            assert_eq!((page.state(), CHANGES.get()), ((40, 40), 0), "{kind}: no item takes the key");
        }
        let items: String = (0..30)
            .map(|index| format!(r#"<ListViewItem Content="{index}" IsEnabled="{}" />"#, index < 3))
            .collect();
        let mut page = Page::show(&format!(
            r#"<ScrollViewer x:Name="Outer" Height="200"><StackPanel>
                <ListView x:Name="List" Width="120" SelectedIndex="2">{items}</ListView></StackPanel></ScrollViewer>"#
        ));
        let outer = page.named("Outer");
        page.press(VK_TAB, 0);
        page.press(VK_PAGE_DOWN, 0);
        assert_eq!(page.state(), (2, 2));
        assert!(ScrollViewer::vertical_offset(&outer) > 100.0, "the key goes on to the outer ScrollViewer");
    }

    #[test]
    fn page_keys_over_items_taller_than_the_list() {
        for kind in LISTS {
            let items: String = (0..8).map(|index| format!(r#"<{kind}Item Content="{index}" Height="420" />"#)).collect();
            let mut page = Page::with_items(kind, &items, r#"SelectedIndex="0""#, "");
            page.press(VK_TAB, 0);
            let mut before = 0;
            while before < 7 {
                page.press(VK_PAGE_DOWN, 0);
                let at = page.state().1;
                assert_eq!(page.state(), (before + 1, before + 1), "{kind}: one item is more than a page");
                let (start, end) = page.span(&page.focused());
                if at < 7 {
                    assert!(start.abs() < 5.0, "{kind}: item {at} starts at {start}");
                } else {
                    assert!(start < 5.0 && end > page.viewport() - 5.0, "{kind}: the last item is at {start}..{end}");
                }
                before = at;
            }
            while before > 0 {
                page.press(VK_PAGE_UP, 0);
                let at = page.state().1;
                // An item of a GridView can leave the view with the row that it shares.
                assert!((1..=if kind == "GridView" { 2 } else { 1 }).contains(&(before - at)), "{kind}: {before} to {at}");
                assert_eq!(page.state().0, at, "{kind}");
                before = at;
            }
        }
    }

    fn sixty_arrows_on_and_back(kind: &str) {
        for (own, horizontal) in [(true, false), (true, true), (false, false), (false, true)] {
            // A GridView has two items in each line.
            let step = if kind == "GridView" { 2 } else { 1 };
            let count = 61 * step as usize;
            let mut page = if horizontal {
                Page::horizontal(kind, &items(kind, count, own), "")
            } else {
                Page::with_items(kind, &numbers(kind, count, own), "", "")
            };
            page.press(VK_TAB, 0);
            let (on, back) = if horizontal { (VK_RIGHT, VK_LEFT) } else { (VK_DOWN, VK_UP) };
            for (key, presses) in [(on, (1..=60).collect::<Vec<_>>()), (back, (0..60).rev().collect())] {
                for press in presses {
                    page.press(key, 0);
                    let at = press * step;
                    let case = format!("{kind}, own {own}, horizontal {horizontal}, key {key} to item {at}");
                    assert_eq!((page.state(), page.trouble()), ((at, at), String::new()), "{case}");
                }
            }
        }
    }

    #[test]
    fn sixty_arrows_on_and_back_keep_the_item_of_a_list_box_in_view() {
        sixty_arrows_on_and_back("ListBox");
    }

    #[test]
    fn sixty_arrows_on_and_back_keep_the_item_of_a_list_view_in_view() {
        sixty_arrows_on_and_back("ListView");
    }

    #[test]
    fn sixty_arrows_on_and_back_keep_the_item_of_a_grid_view_in_view() {
        sixty_arrows_on_and_back("GridView");
    }

    #[test]
    fn arrows_in_a_grid_view_without_a_cache() {
        let panel = r#"<GridView.ItemsPanel><ItemsPanelTemplate><ItemsWrapGrid Orientation="Horizontal"
            CacheLength="0" /></ItemsPanelTemplate></GridView.ItemsPanel>"#;
        let mut page = Page::with_items("GridView", &numbers("GridView", 60, false), "", panel);
        page.press(VK_TAB, 0);
        for (key, presses) in [(VK_DOWN, (1..=20).collect::<Vec<_>>()), (VK_UP, (0..20).rev().collect())] {
            for press in presses {
                page.press(key, 0);
                let at = press * 2;
                assert_eq!((page.state(), page.trouble()), ((at, at), String::new()), "key {key} to {at}");
            }
        }
    }

    #[test]
    fn keys_go_on_from_an_item_that_was_scrolled_away() {
        each_list(|kind, own| {
            let mut page = Page::with_items(kind, &numbers(kind, 60, own), r#"SelectedIndex="30""#, "");
            page.press(VK_TAB, 0);
            let end = ScrollViewer::scrollable_height(&page.viewer());
            // A modern panel pages from the item at the top: up to two pages in all.
            let line = if kind == "GridView" { 2..=2 } else { 1..=1 };
            let step = |key| if [VK_DOWN, VK_PAGE_DOWN].contains(&key) { 1 } else { -1 };
            for (key, offset, moved) in [
                (VK_DOWN, 0.0, &line),
                (VK_UP, end, &line),
                (VK_DOWN, end, &line),
                (VK_UP, 0.0, &line),
                (VK_PAGE_DOWN, 0.0, &(3..=25)),
                (VK_PAGE_UP, end, &(3..=25)),
            ] {
                let from = page.state().1;
                page.scroll_to(offset);
                page.press(key, 0);
                let (selected, at) = page.state();
                let case = format!("{kind} {own} key {key} from {from} to {at} at offset {offset}");
                assert_eq!((selected, page.trouble()), (at, String::new()), "{case}");
                assert!(moved.contains(&((at - from) * step(key))), "{case}");
            }
        });
    }

    /// 20 groups of 8 items with a header above each.
    fn grouped(kind: &str) -> Page {
        use uno_element::GroupStyle;
        use uno_element::selectors::collection_view_source::CollectionViewSource;

        let collection = |values: Vec<Value>| {
            let collection = ItemCollection::create();
            for value in values {
                ItemCollection::append(&collection, value);
            }
            Value::Object(collection)
        };
        let groups = (0..20)
            .map(|group| collection((0..8).map(|item| Value::Str(format!("{group}.{item}").into())).collect()))
            .collect();
        let source = CollectionViewSource::create();
        CollectionViewSource::set_is_source_grouped(&source, true).expect("IsSourceGrouped");
        CollectionViewSource::set_source(&source, collection(groups)).expect("Source");
        let header = uno_xaml::XamlReader::load(
            r#"<DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><TextBlock Text="Group" /></DataTemplate>"#,
            None,
        )
        .expect("DataTemplate");
        let style = GroupStyle::create();
        GroupStyle::set_header_template(&style, Some(&header)).expect("HeaderTemplate");
        let mut page = Page::with_items(kind, "", "", "");
        uno_element::DependencyObjectCollection::append(&ItemsControl::group_style(&page.list), Value::Object(style))
            .expect("GroupStyle");
        ItemsControl::set_items_source(&page.list, Value::Object(source)).expect("ItemsSource");
        page.settle();
        page
    }

    impl Page {
        /// The last item that is wholly in view, counted on (or back) from the focused one.
        fn end_of_page(&self, forward: bool) -> i32 {
            let step = if forward { 1 } else { -1 };
            let mut index = self.state().1;
            while (0..60).contains(&(index + step)) && self.trouble_with(index + step).is_empty() {
                index += step;
            }
            index
        }

        /// [`Page::trouble`], also when a group header covers the focused item.
        fn trouble_under_headers(&self) -> String {
            fn headers(element: &Strong<DependencyObject>, found: &mut Vec<Strong<DependencyObject>>) {
                use uno_meta::tables::{TYPE_GRIDVIEWHEADERITEM, TYPE_LISTVIEWHEADERITEM};
                if [TYPE_GRIDVIEWHEADERITEM, TYPE_LISTVIEWHEADERITEM].contains(&element.type_index().0) {
                    found.push(element.clone());
                    return;
                }
                for index in 0..VisualTreeHelper::get_children_count(element) {
                    if let Some(child) = VisualTreeHelper::get_child(element, index as i32) {
                        headers(&child, found);
                    }
                }
            }
            let trouble = self.trouble();
            if !trouble.is_empty() {
                return trouble;
            }
            let mut found = Vec::new();
            headers(&self.list, &mut found);
            assert!(!found.is_empty(), "the list has group headers");
            let (start, end) = self.span(&self.focused());
            for header in found {
                let (top, bottom) = self.span(&header);
                if top < end - 0.5 && bottom > start + 0.5 {
                    return format!("a header at {top}..{bottom} covers the item at {start}..{end}");
                }
            }
            String::new()
        }
    }

    #[test]
    fn code_and_tab_reach_any_item_of_a_grouped_list() {
        for kind in ["ListView", "GridView"] {
            let mut page = grouped(kind);
            page.press(VK_TAB, 0);
            for index in [70, 12, 131, 72, 159, 1] {
                Selector::set_selected_index(&page.list, index).expect("SelectedIndex");
                page.settle();
                assert_eq!((page.state(), page.trouble_under_headers()), ((index, index), String::new()), "{kind}");
            }
            page.press(VK_TAB, 0);
            Selector::set_selected_index(&page.list, 90).expect("SelectedIndex");
            page.settle();
            page.press(VK_TAB, SHIFT);
            assert_eq!((page.state(), page.trouble_under_headers()), ((90, 90), String::new()), "{kind} Shift+Tab");
            page.press(VK_DOWN, 0);
            assert_eq!((page.state(), page.trouble_under_headers()), ((91, 91), String::new()), "{kind} Down");
        }
    }

    #[test]
    fn keys_in_a_grouped_list() {
        for kind in ["ListView", "GridView"] {
            let mut page = grouped(kind);
            page.press(VK_TAB, 0);
            for (key, target) in [(VK_END, 159), (VK_HOME, 0), (VK_END, 159), (VK_HOME, 0)] {
                page.press(key, 0);
                assert_eq!((page.state(), page.trouble_under_headers()), ((target, target), String::new()), "{kind} key {key}");
            }
            for (key, end) in [(VK_PAGE_DOWN, 159), (VK_PAGE_UP, 0)] {
                let mut before = page.state().1;
                while before != end {
                    page.press(key, 0);
                    let at = page.state().1;
                    let moved = if key == VK_PAGE_DOWN { at - before } else { before - at };
                    assert!((1..=20).contains(&moved), "{kind} key {key}: from {before} to {at}");
                    assert_eq!((page.state().0, page.trouble_under_headers()), (at, String::new()), "{kind} key {key}");
                    before = at;
                }
            }
            for press in (1..=60).chain((0..60).rev()) {
                let key = if page.state().1 < press { VK_DOWN } else { VK_UP };
                page.press(key, 0);
                assert_eq!((page.state(), page.trouble_under_headers()), ((press, press), String::new()), "{kind} item {press}");
            }
        }
    }

    #[test]
    fn page_keys_in_an_open_combo_box() {
        use uno_element::dropdowns::combo_box::ComboBox;

        let mut page = Page::new("ComboBox", 60, "", "");
        page.press(VK_TAB, 0);
        ComboBox::set_is_drop_down_open(&page.list, true).expect("IsDropDownOpen");
        page.settle();
        let shown = |page: &Page| (page.span(&page.container(1)).0 - page.span(&page.container(0)).0, page.viewport());
        let (line, viewport) = shown(&page);
        let mut seen = Vec::new();
        for key in [VK_DOWN, VK_PAGE_DOWN, VK_PAGE_DOWN, VK_END, VK_PAGE_UP, VK_HOME] {
            page.press(key, 0);
            assert_eq!((page.state().0, page.trouble()), (-1, String::new()), "key {key} after {seen:?}");
            seen.push(page.state().1);
        }
        let page_of = (viewport / line) as i32;
        assert_eq!((seen[0], seen[3], seen[5]), (1, 59, 0));
        assert!((seen[1] - page_of).abs() <= 1, "a page has {page_of} items: {seen:?}");
        assert!((seen[2] - seen[1] - page_of).abs() <= 1, "a page has {page_of} items: {seen:?}");
        assert!((59 - seen[4] - page_of).abs() <= 1, "a page has {page_of} items: {seen:?}");
        page.press(VK_PAGE_DOWN, 0);
        let chosen = page.state().1;
        page.press(13, 0);
        assert_eq!(Selector::selected_index(&page.list), chosen, "Enter selects");
        for (key, target) in [(VK_END, 59), (VK_HOME, 0)] {
            page.press(key, 0);
            assert_eq!(Selector::selected_index(&page.list), target, "closed, key {key}");
        }
    }

    /// Given_ListViewBase.cs:2399-2428. Three Fluent items of 40 fit in 120, so the last offset of
    /// the upstream test is 0; one more Down sees a scroll.
    #[test]
    fn when_arrow_keys_list_view_only_scrolled_as_needed() {
        let mut page = Page::show(&format!(
            r#"<ListView x:Name="List" Height="120">{}</ListView>"#,
            [1, 2, 3, 4, 5].map(|item| format!("<x:String>{item}</x:String>")).concat()
        ));
        let item = page.container(0);
        assert!(UIElement::focus(&item, uno_element::FocusState::Programmatic));
        page.settle();
        assert_eq!(page.offset(), 0.0);
        page.press(VK_DOWN, 0);
        assert_eq!(page.offset(), 0.0);
        page.press(VK_DOWN, 0);
        let height = f64::from(UIElement::render_size(&item).height);
        assert!((page.offset() - (height * 3.0 - 120.0)).abs() <= 2.0, "{}", page.offset());

        page.press(VK_DOWN, 0);
        assert_eq!(page.offset(), 40.0, "the fourth item needs one line");
    }

    /// Given_ListViewBase.cs:4922-4938, with `GetItemCutOffAtBottom`.
    #[test]
    fn when_selection_changed_with_focus_partially_visible_item_is_scrolled_minimally() {
        let mut page = Page::show(&format!(
            r#"<ListView x:Name="List" Width="400" Height="220">{}</ListView>"#,
            numbers("ListView", 100, false)
        ));
        assert!(UIElement::focus(&page.container(0), uno_element::FocusState::Programmatic));
        page.settle();
        let viewport = page.viewport();
        let (edge, hidden) = (0..100)
            .find_map(|index| {
                let (top, bottom) = page.span(&page.container(index));
                (top < viewport && bottom > viewport + 1.0).then_some((index, bottom - viewport))
            })
            .expect("an item is cut off at the bottom of the viewport");
        Selector::set_selected_index(&page.list, edge).expect("SelectedIndex");
        page.settle();
        assert!(page.offset() > 0.0, "the selected item is brought into view");
        assert!((page.offset() - hidden).abs() <= 1.0, "scrolled by {} to show {hidden} more", page.offset());
    }

    /// Given_ListViewBase.cs:4875-4889. The focus is on the Button before the list.
    #[test]
    fn when_selection_changed_without_focus_item_is_not_brought_into_view() {
        let mut page = Page::show(&format!(
            r#"<ListView x:Name="List" Width="400" Height="200">{}</ListView>"#,
            numbers("ListView", 100, false)
        ));
        let item = ItemCollection::get_at(&ItemsControl::items(&page.list), 50).expect("item 50");
        Selector::set_selected_item(&page.list, item).expect("SelectedItem");
        page.settle();
        assert_eq!(Selector::selected_index(&page.list), 50);
        assert_eq!(page.offset(), 0.0, "selecting from code must not scroll a list that has no focus");
    }
}

// The host clears to transparent. At scale one the backplate sample misses both
// rings, the selection mark and the content, so its RGBA is the theme brush itself.
struct Chrome {
    host: HeadlessHost,
    list: Strong<DependencyObject>,
    item: Strong<DependencyObject>,
    presenter: Strong<DependencyObject>,
}

impl Chrome {
    fn new(grid: bool, settings: FixedSystemSettings) -> Self {
        let mut host = window(200);
        uno_host_headless::apply_system_settings(std::sync::Arc::new(settings), 1.0);
        let (list, item) = if grid {
            (GridView::create(), GridViewItem::create())
        } else {
            (ListView::create(), ListViewItem::create())
        };
        ContentControl::set_content(&item, Value::Str("I".into())).unwrap();
        ItemCollection::append(&ItemsControl::items(&list), Value::Object(item.clone()));
        host.set_content(list.clone()).unwrap();
        host.run_until_idle().unwrap();
        let presenter = Control::template_root(&item).unwrap();
        Self { host, list, item, presenter }
    }

    fn mouse(&mut self, kind: InputKind, x: f64) {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if kind == InputKind::PointerDown {
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        let event = InputEvent::new(kind, 1_000_000)
            .with_pointer(1, PointerDeviceKind::Mouse, x, 20.0)
            .with_flags(flags);
        self.host.input(&event).unwrap();
        self.host.run_until_idle().unwrap();
    }

    fn brush(&self, property: u32) -> [u8; 4] {
        let Value::Object(brush) = self.presenter.get_value(PropertyIndex(property)) else {
            panic!("missing theme brush {property}");
        };
        let c = SolidColorBrush::color(&brush).unwrap();
        [c.r, c.g, c.b, c.a]
    }

    fn backplate(&self, property: u32) {
        assert_eq!(pixel(&self.host.pixels(), 200, 35, 20), self.brush(property), "brush {property}");
    }
}

fn check_backplates(grid: bool, settings: FixedSystemSettings) {
    use uno_meta::tables::*;
    let mut page = Chrome::new(grid, settings);
    let rest = pixel(&page.host.pixels(), 200, 35, 20);
    page.mouse(InputKind::PointerMove, 20.0);
    page.backplate(PROP_LISTVIEWITEMPRESENTER_POINTEROVERBACKGROUND);
    assert_eq!(page.brush(PROP_CONTENTPRESENTER_FOREGROUND), page.brush(PROP_LISTVIEWITEMPRESENTER_POINTEROVERFOREGROUND));
    page.mouse(InputKind::PointerDown, 20.0);
    page.backplate(PROP_LISTVIEWITEMPRESENTER_PRESSEDBACKGROUND);
    page.mouse(InputKind::PointerUp, 20.0);
    assert_eq!(Selector::selected_index(&page.list), 0);
    page.backplate(PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBACKGROUND);
    page.mouse(InputKind::PointerMove, 250.0);
    page.backplate(PROP_LISTVIEWITEMPRESENTER_SELECTEDBACKGROUND);
    let edge = if grid { PROP_LISTVIEWITEMPRESENTER_SELECTEDBORDERBRUSH } else { PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORBRUSH };
    assert_eq!(pixel(&page.host.pixels(), 200, if grid { 0 } else { 5 }, 20), page.brush(edge));
    page.mouse(InputKind::PointerMove, 20.0);
    page.mouse(InputKind::PointerDown, 20.0);
    page.backplate(PROP_LISTVIEWITEMPRESENTER_SELECTEDPRESSEDBACKGROUND);
    set_enabled(&page.item, false);
    page.host.run_until_idle().unwrap();
    page.backplate(PROP_LISTVIEWITEMPRESENTER_SELECTEDDISABLEDBACKGROUND);
    Selector::set_selected_index(&page.list, -1).unwrap();
    page.host.run_until_idle().unwrap();
    assert_eq!(pixel(&page.host.pixels(), 200, 35, 20), rest);
}

#[test]
fn list_items_show_the_pointer_and_the_press() {
    for settings in [FixedSystemSettings::light(), FixedSystemSettings::dark()] {
        check_backplates(false, settings);
    }
}

#[test]
fn grid_items_show_the_pointer_and_the_press() {
    for settings in [FixedSystemSettings::light(), FixedSystemSettings::dark()] {
        check_backplates(true, settings);
    }
}

fn contrast() -> FixedSystemSettings {
    let mut settings = FixedSystemSettings { high_contrast: true, ..FixedSystemSettings::dark() };
    // Supply distinct system colors from the built-in palette. The headless
    // settings have no platform high-contrast colors of their own.
    for (key, resource) in [
        ("SystemColorWindowColor", "SystemBaseHighColor"),
        ("SystemColorWindowTextColor", "SystemChromeWhiteColor"),
        ("SystemColorHighlightColor", "SystemChromeHighColor"),
        ("SystemColorHighlightTextColor", "SystemChromeMediumColor"),
        ("SystemColorGrayTextColor", "SystemChromeHighColor"),
    ] {
        let Some(Value::Struct(uno_props::StructValue::Color(color))) =
            uno_styling::framework_theming::built_in_system_resource(resource, uno_props::Theme::Light, false)
        else { panic!("theme color {resource}") };
        settings.palette.push((key, color));
    }
    settings
}

#[test]
fn list_items_in_high_contrast() {
    use uno_meta::tables::*;
    for grid in [false, true] {
        let mut page = Chrome::new(grid, contrast());
        page.mouse(InputKind::PointerMove, 20.0);
        page.backplate(PROP_LISTVIEWITEMPRESENTER_POINTEROVERBACKGROUND);
        if grid {
            assert_eq!(pixel(&page.host.pixels(), 200, 0, 20), page.brush(PROP_LISTVIEWITEMPRESENTER_POINTEROVERBORDERBRUSH));
        }
        for kind in [InputKind::PointerMove, InputKind::PointerDown] {
            page.mouse(kind, 20.0);
            assert_eq!(page.brush(PROP_CONTENTPRESENTER_FOREGROUND), page.brush(PROP_LISTVIEWITEMPRESENTER_POINTEROVERFOREGROUND));
        }
        page.backplate(PROP_LISTVIEWITEMPRESENTER_PRESSEDBACKGROUND);
        page.mouse(InputKind::PointerUp, 20.0);
        page.backplate(PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBACKGROUND);
        page.mouse(InputKind::PointerMove, 250.0);
        page.backplate(PROP_LISTVIEWITEMPRESENTER_SELECTEDBACKGROUND);
    }
}

#[test]
fn the_backplate_of_a_grid_item_makes_room_for_an_opaque_border() {
    use uno_meta::tables::*;
    for settings in [FixedSystemSettings::light(), FixedSystemSettings::dark(), contrast()] {
        let high_contrast = settings.high_contrast;
        let mut page = Chrome::new(true, settings);
        let cases = [
            (PROP_LISTVIEWITEMPRESENTER_POINTEROVERBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_POINTEROVERBACKGROUND, high_contrast),
            (PROP_LISTVIEWITEMPRESENTER_SELECTEDBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTEDBACKGROUND, true),
            (PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBACKGROUND, true),
            (PROP_LISTVIEWITEMPRESENTER_SELECTEDPRESSEDBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTEDPRESSEDBACKGROUND, true),
            (PROP_LISTVIEWITEMPRESENTER_SELECTEDDISABLEDBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTEDDISABLEDBACKGROUND, high_contrast),
        ];
        for (step, (border, fill, inset)) in cases.into_iter().enumerate() {
            match step {
                0 | 2 => page.mouse(InputKind::PointerMove, 20.0),
                1 => {
                    page.mouse(InputKind::PointerMove, 250.0);
                    Selector::set_selected_index(&page.list, 0).unwrap();
                }
                3 => page.mouse(InputKind::PointerDown, 20.0),
                _ => set_enabled(&page.item, false),
            }
            // Use an opaque theme fill with a half-opacity copy of the theme border.
            // The edge reveals the inset even when the original border hid it entirely.
            let Value::Object(theme) = page.presenter.get_value(PropertyIndex(border)) else { panic!("border") };
            let color = SolidColorBrush::color(&theme).unwrap();
            assert_eq!(color.a == u8::MAX, inset, "border {border}");
            let copy = SolidColorBrush::create();
            copy.set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), Value::Struct(uno_props::StructValue::Color(color))).unwrap();
            copy.set_value(PropertyIndex(PROP_BRUSH_OPACITY), Value::F64(0.5)).unwrap();
            let opaque = page.presenter.get_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_SELECTEDINNERBORDERBRUSH));
            page.presenter.set_value(PropertyIndex(fill), opaque).unwrap();
            page.presenter.set_value(PropertyIndex(border), Value::Object(copy)).unwrap();
            page.host.run_until_idle().unwrap();
            let frame = page.host.pixels();
            assert_eq!(pixel(&frame, 200, 0, 20)[3] < u8::MAX, inset, "border {border}");
            assert_eq!(pixel(&frame, 200, 1, 20)[3], u8::MAX, "only one pixel of inset");
        }
    }
}

//! The upstream theme rows of flyouts, menus, tooltips and the ComboBox, with the Fluent
//! templates (TREE-08, RES-05; plan 11-09).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTip_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ComboBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs
//!
//! `ThemeHelper.UseApplicationDarkTheme` is `Application.RequestedTheme` here,
//! `UseSystemThemeOverride` is the system settings of the host, and `UseDarkTheme` sets
//! `RequestedTheme` on the harness root above the test content. Each test has its own thread, and
//! so its own application, so no theme has to be put back.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;

use uno_base::Strong;
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::navigation::Frame;
use uno_element::scrolling::ScrollBar;
use uno_element::text_editing::TextBox;
use uno_element::tool_tip_service::{get_tool_tip, set_tool_tip};
use uno_element::{
    Border, Button, ContentControl, Control, Flyout, FlyoutBase, FocusState, FrameworkElement,
    ItemCollection, ItemsControl, MenuFlyout, MenuFlyoutItem, Page, Popup, RoutedEventArgs, StackPanel, TextBlock,
    ToolTip, UIElement, VisualStateManager, VisualTreeHelper,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BRUSH_OPACITY, PROP_BUTTON_FLYOUT,
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_FOREGROUND, PROP_FLYOUT_CONTENT,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_MENUFLYOUTITEM_TEXT, PROP_TEXTBLOCK_FOREGROUND,
    PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_VISIBILITY, PROP_USERCONTROL_CONTENT, PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR,
    TYPE_ACRYLICBRUSH, TYPE_TEXTBLOCK,
};
use uno_props::{DependencyObject, PropertyChange, SolidColorBrush, StructValue, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_styling::application::{APPLICATION_THEME_DARK, APPLICATION_THEME_LIGHT};
use uno_styling::framework_theming::{
    FixedSystemSettings, install_system_settings, notify_system_settings_changed,
};
use uno_types::Color;

type Element = Strong<DependencyObject>;

const LIGHT: i64 = 1;
const DARK: i64 = 2;

const fn argb(a: u8, r: u8, g: u8, b: u8) -> Color {
    Color { a, r, g, b }
}

const WHITE: Color = argb(255, 255, 255, 255);
const GREEN: Color = argb(255, 0, 128, 0);
/// `TextControlBackgroundFocused` of the dark theme. It shows that the Focused state ran and was
/// resolved Dark; the dark text brushes are all the same light brush.
const DARK_FOCUSED_BACKGROUND: Color = argb(0xB3, 0x1E, 0x1E, 0x1E);

// ---- helpers ----

fn set(object: &DependencyObject, property: u32, value: Value) {
    object
        .set_value(PropertyIndex(property), value)
        .expect("set");
}

fn object(owner: &DependencyObject, property: u32) -> Element {
    match owner.get_value(PropertyIndex(property)) {
        Value::Object(object) => object,
        other => panic!("expected an object, got {other:?}"),
    }
}

fn named(root: &Element, name: &str) -> Element {
    FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no {name}"))
}

/// `(element.<property> as SolidColorBrush)?.Color`.
fn solid_color(element: &DependencyObject, property: u32) -> Option<Color> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => SolidColorBrush::color(&brush),
        _ => None,
    }
}

fn is_light(color: Color) -> bool {
    (u16::from(color.r) + u16::from(color.g) + u16::from(color.b)) / 3 > 200
}

fn theme_of(element: &DependencyObject) -> i64 {
    FrameworkElement::actual_theme(element)
}

fn set_theme(host: &mut HeadlessHost, element: &DependencyObject, theme: i64) {
    set(
        element,
        PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
        Value::Enum(theme),
    );
    host.run_until_idle().expect("idle");
}

fn use_application_theme(theme: i64) {
    Application::set_requested_theme(theme).expect("Application.RequestedTheme");
}

/// A Fluent window with `content` in it.
fn show(content: &Element) -> HeadlessHost {
    let mut host = HeadlessHost::new(800.0, 600.0, 1.0).expect("headless host");
    support::install_fluent();
    host.set_content(content.clone()).expect("content");
    host.run_until_idle().expect("the page settles");
    host
}

/// A Fluent window with `content` below the harness root that `ThemeHelper.UseDarkTheme` themes.
fn show_in_harness(content: &Element) -> (HeadlessHost, Element) {
    let harness = Border::create();
    Border::set_child(&harness, Some(content)).expect("WindowContent");
    (show(&harness), harness)
}

fn sized(element: Element, size: f64) -> Element {
    set(&element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(size));
    set(&element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(size));
    element
}

fn themed_border(theme: i64, child: &Element) -> Element {
    let border = sized(Border::create(), 200.0);
    set(
        &border,
        PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
        Value::Enum(theme),
    );
    Border::set_child(&border, Some(child)).expect("Border.Child");
    border
}

/// `new Button { Content = "Open Flyout" }` with an attached flyout around a TextBlock.
fn button_with_attached_flyout() -> (Element, Element, Element) {
    let button = Button::create();
    ContentControl::set_content(&button, Value::Str("Open Flyout".into())).expect("Content");
    let content = TextBlock::create();
    set(
        &content,
        PROP_TEXTBLOCK_TEXT,
        Value::Str("Flyout Content".into()),
    );
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(content.clone())).expect("Flyout.Content");
    FlyoutBase::set_attached_flyout(&button, Some(&flyout)).expect("SetAttachedFlyout");
    (button, flyout, content)
}

fn show_attached(host: &mut HeadlessHost, button: &Element, flyout: &Element) {
    FlyoutBase::show_attached_flyout(button);
    host.run_until_idle().expect("idle");
    assert!(FlyoutBase::is_open(flyout), "ShowAttachedFlyout");
}

fn show_at(host: &mut HeadlessHost, flyout: &Element, target: &Element) {
    FlyoutBase::show_at(flyout, target).expect("ShowAt");
    host.run_until_idle().expect("idle");
    assert!(FlyoutBase::is_open(flyout), "ShowAt");
}

/// A Light `StackPanel` with a button whose `MenuFlyout` has `count` items.
fn panel_with_menu(count: usize) -> (Element, Element, Element, Vec<Element>) {
    let root = sized(StackPanel::create(), 200.0);
    set(
        &root,
        PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
        Value::Enum(LIGHT),
    );
    let button = Button::create();
    ContentControl::set_content(&button, Value::Str("Click me".into())).expect("Content");
    let menu = MenuFlyout::create();
    let items = (1..=count)
        .map(|number| {
            let item = MenuFlyoutItem::create();
            let text = format!("Item {number}");
            set(
                &item,
                PROP_MENUFLYOUTITEM_TEXT,
                Value::Str(text.as_str().into()),
            );
            ItemCollection::append(&MenuFlyout::items(&menu), Value::Object(item.clone()));
            item
        })
        .collect();
    set(&button, PROP_BUTTON_FLYOUT, Value::Object(menu.clone()));
    append_child(&root, &button);
    (root, button, menu, items)
}

fn append_child(panel: &Element, child: &Element) {
    let children = uno_element::Panel::children(panel).expect("Children");
    uno_element::UIElementCollection::append(&children, Value::Object(child.clone()))
        .expect("append");
}

fn descendant(root: &Element, accepts: &dyn Fn(&DependencyObject) -> bool) -> Option<Element> {
    (0..VisualTreeHelper::get_children_count(root)).find_map(|index| {
        let child = VisualTreeHelper::get_child(root, index as i32)?;
        if accepts(&child) {
            return Some(child);
        }
        descendant(&child, accepts)
    })
}

// ---- Given_ElementTheme: flyouts ----

#[test]
fn when_flyout_opened_from_dark_region_has_dark_theme() {
    let (button, flyout, content) = button_with_attached_flyout();
    let mut host = show(&themed_border(DARK, &button));
    show_attached(&mut host, &button, &flyout);
    assert_eq!(
        theme_of(&content),
        DARK,
        "Flyout content should have Dark theme when opened from Dark-themed region"
    );
}

#[test]
fn when_flyout_placement_target_theme_changes_flyout_updates() {
    let (button, flyout, content) = button_with_attached_flyout();
    let inner = sized(Border::create(), 150.0);
    Border::set_child(&inner, Some(&button)).expect("Border.Child");
    let root = themed_border(LIGHT, &inner);
    let mut host = show(&root);
    show_attached(&mut host, &button, &flyout);
    assert_eq!(
        theme_of(&content),
        LIGHT,
        "Flyout should start with Light theme"
    );

    set_theme(&mut host, &root, DARK);
    assert_eq!(
        theme_of(&content),
        DARK,
        "Flyout content should update when ancestor's theme changes"
    );
}

#[test]
fn when_flyout_target_theme_changes_flyout_updates() {
    let (button, flyout, content) = button_with_attached_flyout();
    let root = themed_border(LIGHT, &button);
    let mut host = show(&root);
    show_attached(&mut host, &button, &flyout);
    assert_eq!(theme_of(&content), LIGHT);

    set_theme(&mut host, &root, DARK);
    assert_eq!(
        theme_of(&content),
        DARK,
        "Flyout content should update when placement target's theme changes"
    );
}

#[test]
fn when_nested_theme_boundary_flyout_gets_nearest_theme() {
    let (button, flyout, content) = button_with_attached_flyout();
    let inner = themed_border(DARK, &button);
    let mut host = show(&themed_border(LIGHT, &inner));
    show_attached(&mut host, &button, &flyout);
    assert_eq!(
        theme_of(&content),
        DARK,
        "Flyout should get Dark theme from nearest ancestor, not Light from outer"
    );
}

#[test]
fn when_menu_flyout_open_during_theme_change_pointer_over_updates() {
    let (root, button, menu, items) = panel_with_menu(1);
    let mut host = show(&root);
    show_at(&mut host, &menu, &button);
    assert!(VisualStateManager::go_to_state(
        &items[0],
        "PointerOver",
        false
    ));
    host.run_until_idle().expect("idle");
    let light = solid_color(&items[0], PROP_CONTROL_FOREGROUND);

    set_theme(&mut host, &root, DARK);
    let dark = solid_color(&items[0], PROP_CONTROL_FOREGROUND);
    assert!(
        light.is_some(),
        "Item should have foreground in Light PointerOver"
    );
    assert!(
        dark.is_some(),
        "Item should have foreground in Dark PointerOver"
    );
    assert_ne!(
        light, dark,
        "MenuFlyoutItem PointerOver foreground should differ between themes"
    );
}

#[test]
fn when_menu_flyout_opened_after_theme_change_items_use_new_theme() {
    use_application_theme(APPLICATION_THEME_LIGHT);
    let (root, button, menu, items) = panel_with_menu(2);
    let mut host = show(&root);
    set_theme(&mut host, &root, DARK);
    show_at(&mut host, &menu, &button);

    let layout_root =
        Control::get_template_child(&items[0], "LayoutRoot").expect("the item's LayoutRoot");
    assert_eq!(
        theme_of(&items[0]),
        DARK,
        "MenuFlyoutItem should have Dark theme after parent theme change"
    );
    assert_eq!(
        theme_of(&layout_root),
        DARK,
        "MenuFlyoutItem layout root should have Dark theme"
    );
}

// ---- Given_Flyout and Given_MenuFlyout: the owner's theme in an app of the other one ----

const NAMESPACES: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

/// A `Border` with `root_theme` that declares `key` as Green for Light and Red for Dark.
fn sentinel_page(root_theme: &str, key: &str, content: &str) -> String {
    format!(
        r#"<Border {NAMESPACES} RequestedTheme="{root_theme}">
    <Border.Resources>
        <ResourceDictionary>
            <ResourceDictionary.ThemeDictionaries>
                <ResourceDictionary x:Key="Light"><SolidColorBrush x:Key="{key}" Color="Green" /></ResourceDictionary>
                <ResourceDictionary x:Key="Dark"><SolidColorBrush x:Key="{key}" Color="Red" /></ResourceDictionary>
                <ResourceDictionary x:Key="Default"><SolidColorBrush x:Key="{key}" Color="Red" /></ResourceDictionary>
            </ResourceDictionary.ThemeDictionaries>
        </ResourceDictionary>
    </Border.Resources>
    {content}
</Border>"#
    )
}

const FLYOUT_BUTTON: &str = r#"<Button x:Name="btn" Content="Open">
    <Button.Flyout>
        <Flyout>
            <Border x:Name="flyoutContent" Width="50" Height="50"
                    Background="{ThemeResource FlyoutContentBrush}" />
        </Flyout>
    </Button.Flyout>
</Button>"#;

const MENU_BUTTON: &str = r#"<Button x:Name="Owner" Content="Owner">
    <Button.Flyout>
        <MenuFlyout>
            <MenuFlyoutItem x:Name="MenuItem" Text="Item" Foreground="{ThemeResource MenuItemBrush}" />
        </MenuFlyout>
    </Button.Flyout>
</Button>"#;

/// Loads `xaml` under a dark application, in a `Border` as upstream does.
fn load_in_dark_app(xaml: &str) -> (HeadlessHost, Element) {
    use_application_theme(APPLICATION_THEME_DARK);
    let host = support::load(xaml);
    let root = Border::create();
    Border::set_child(&root, Some(&host)).expect("Border.Child");
    let window = show(&root);
    assert_eq!(theme_of(&root), DARK, "the application is Dark");
    (window, host)
}

#[test]
fn when_flyout_opened_from_inner_light_boundary_resolves_light_theme_resource() {
    let mut host = HeadlessHost::new(800.0, 600.0, 1.0).expect("headless host");
    install_system_settings(Arc::new(FixedSystemSettings::dark()));
    notify_system_settings_changed();
    let root = support::load(&sentinel_page(
        "Dark",
        "FlyoutContentBrush",
        &format!(r#"<Border RequestedTheme="Light">{FLYOUT_BUTTON}</Border>"#),
    ));
    host.set_content(root.clone()).expect("content");
    host.run_until_idle().expect("the page settles");
    let button = named(&root, "btn");
    let flyout = object(&button, PROP_BUTTON_FLYOUT);
    let content = object(&flyout, PROP_FLYOUT_CONTENT);

    show_at(&mut host, &flyout, &button);
    assert_eq!(
        theme_of(&content),
        LIGHT,
        "Flyout content should inherit Light from the inner theme boundary"
    );
    assert_eq!(
        solid_color(&content, PROP_BORDER_BACKGROUND),
        Some(GREEN),
        "Red: resolved against the outer or the application theme"
    );
}

#[test]
fn when_flyout_opened_from_light_subtree_under_dark_app_resolves_light_theme_resource() {
    use_application_theme(APPLICATION_THEME_DARK);
    let root = support::load(&sentinel_page("Light", "FlyoutContentBrush", FLYOUT_BUTTON));
    let mut host = show(&root);
    let button = named(&root, "btn");
    let flyout = object(&button, PROP_BUTTON_FLYOUT);
    let content = object(&flyout, PROP_FLYOUT_CONTENT);

    show_at(&mut host, &flyout, &button);
    assert_eq!(
        theme_of(&content),
        LIGHT,
        "Flyout content should inherit Light even though the app is Dark"
    );
    assert_eq!(
        solid_color(&content, PROP_BORDER_BACKGROUND),
        Some(GREEN),
        "Red: resolved against the application theme"
    );
}

#[test]
fn when_flyout_menu_uses_owner_subtree_theme_light_under_dark_app() {
    let (mut window, host) = load_in_dark_app(&sentinel_page(
        "Light",
        "MenuItemBrush",
        r#"<Button x:Name="Owner" Content="Owner">
            <Button.Flyout>
                <Flyout>
                    <TextBlock x:Name="MenuLabel" Text="Menu" Foreground="{ThemeResource MenuItemBrush}" />
                </Flyout>
            </Button.Flyout>
        </Button>"#,
    ));
    let owner = named(&host, "Owner");
    let flyout = object(&owner, PROP_BUTTON_FLYOUT);
    let label = object(&flyout, PROP_FLYOUT_CONTENT);

    show_at(&mut window, &flyout, &owner);
    assert_eq!(
        theme_of(&owner),
        LIGHT,
        "Owner should be in the Light subtree."
    );
    assert_eq!(
        theme_of(&label),
        LIGHT,
        "Flyout content should inherit the owner's Light theme."
    );
    assert_eq!(
        solid_color(&label, PROP_TEXTBLOCK_FOREGROUND),
        Some(GREEN),
        "Red: resolved against the application theme"
    );
}

#[test]
fn when_menu_flyout_item_uses_owner_subtree_theme_light_under_dark_app() {
    let (mut window, host) =
        load_in_dark_app(&sentinel_page("Light", "MenuItemBrush", MENU_BUTTON));
    let owner = named(&host, "Owner");
    let item = named(&host, "MenuItem");

    show_at(&mut window, &object(&owner, PROP_BUTTON_FLYOUT), &owner);
    assert_eq!(
        theme_of(&owner),
        LIGHT,
        "Owner should be in the Light subtree."
    );
    assert_eq!(
        theme_of(&item),
        LIGHT,
        "Menu item should inherit the owner's Light theme."
    );
    assert_eq!(
        solid_color(&item, PROP_CONTROL_FOREGROUND),
        Some(GREEN),
        "Red: resolved against the application theme"
    );
}

thread_local! {
    static FOREGROUNDS: RefCell<Vec<Option<Color>>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_foreground(
    _: *mut c_void,
    sender: *const DependencyObject,
    _: *const PropertyChange,
) {
    // SAFETY: the property system passes the live object that changed.
    let color = solid_color(unsafe { &*sender }, PROP_CONTROL_FOREGROUND);
    FOREGROUNDS.with_borrow_mut(|seen| seen.push(color));
}

/// Pixels of `frame` that are more red than anything else, as the Red sentinel's text is.
fn red_pixels(frame: &[u8]) -> usize {
    frame
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > p[1].saturating_add(60) && p[0] > p[2].saturating_add(60))
        .count()
}

fn green_pixels(frame: &[u8]) -> usize {
    frame
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[1] > p[0].saturating_add(60) && p[1] > p[2].saturating_add(60))
        .count()
}

/// Upstream takes the brush at four checkpoints. The frames are looked at here too, from the first
/// one that is drawn after `ShowAt`.
#[test]
fn when_menu_flyout_opens_first_time_foreground_should_not_flash_wrong_theme() {
    let (mut window, host) =
        load_in_dark_app(&sentinel_page("Light", "MenuItemBrush", MENU_BUTTON));
    let owner = named(&host, "Owner");
    let item = named(&host, "MenuItem");
    let property = PropertyIndex(PROP_CONTROL_FOREGROUND);
    let token =
        item.register_property_changed_callback(property, record_foreground, std::ptr::null_mut());

    let menu = object(&owner, PROP_BUTTON_FLYOUT);
    FlyoutBase::show_at(&menu, &owner).expect("ShowAt");
    let foreground = || solid_color(&item, PROP_CONTROL_FOREGROUND);
    assert_eq!(
        foreground(),
        Some(GREEN),
        "after-show-sync; the changes were {:?}",
        FOREGROUNDS.take()
    );

    let mut first_with_text = None;
    for frame in 0..30 {
        window.pump_frames(1).expect("frame");
        let pixels = window.pixels();
        assert_eq!(foreground(), Some(GREEN), "frame {frame}");
        assert_eq!(red_pixels(&pixels), 0, "frame {frame} has red text");
        if first_with_text.is_none() && green_pixels(&pixels) > 0 {
            first_with_text = Some(frame);
        }
    }
    assert!(
        first_with_text.is_some(),
        "no frame shows the menu item in Green"
    );
    window.run_until_idle().expect("idle");
    item.unregister_property_changed_callback(property, token);
    assert_eq!(
        theme_of(&item),
        LIGHT,
        "Menu item should inherit the owner's Light theme."
    );
    assert_eq!(foreground(), Some(GREEN), "the final Foreground");
}

#[test]
fn when_tool_tip_label_uses_owner_subtree_theme_light_under_dark_app() {
    let (mut window, host) = load_in_dark_app(&sentinel_page(
        "Light",
        "LabelForegroundBrush",
        r#"<Border x:Name="Owner" Width="120" Height="40">
            <ToolTipService.ToolTip>
                <ToolTip>
                    <TextBlock Text="Label" Foreground="{ThemeResource LabelForegroundBrush}" />
                </ToolTip>
            </ToolTipService.ToolTip>
        </Border>"#,
    ));
    let owner = named(&host, "Owner");
    let Value::Object(tool_tip) = get_tool_tip(&owner) else {
        panic!("the owner has a ToolTip")
    };
    let label = object(&tool_tip, PROP_CONTENTCONTROL_CONTENT);

    ToolTip::set_is_open(&tool_tip, true).expect("IsOpen");
    window.run_until_idle().expect("idle");
    assert_eq!(
        VisualTreeHelper::get_open_popups(window.content_root()).len(),
        1
    );
    assert_eq!(
        theme_of(&owner),
        LIGHT,
        "Owner should be in the Light subtree."
    );
    assert_eq!(
        theme_of(&label),
        LIGHT,
        "ToolTip label should inherit the owner's Light theme."
    );
    assert_eq!(
        solid_color(&label, PROP_TEXTBLOCK_FOREGROUND),
        Some(GREEN),
        "Red: resolved against the application theme"
    );
}

thread_local! {
    static TOOL_TIPS_CLOSED: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_closed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    TOOL_TIPS_CLOSED.set(TOOL_TIPS_CLOSED.get() + 1);
}

/// `FadeInThemeAnimation` and `FadeOutThemeAnimation` of ToolTip_themeresources.xaml:59-70, 167 ms
/// each, with `theme` (ToolTip_Partial.cpp:425-513).
fn check_that_a_tool_tip_fades(theme: &Element) {
    let mut host = HeadlessHost::new(800.0, 600.0, 1.0).expect("headless host");
    ResourceDictionary::merge(&Application::resources(), theme).expect("XamlControlsResources");
    let owner = sized(Border::create(), 100.0);
    let tool_tip = ToolTip::create();
    ContentControl::set_content(&tool_tip, Value::Str("tip".into())).expect("Content");
    set_tool_tip(&owner, Value::Object(tool_tip.clone())).expect("ToolTip");
    ToolTip::add_closed_handler(&tool_tip, count_closed, std::ptr::null_mut(), None);
    host.set_content(owner).expect("content");
    host.run_until_idle().expect("the page settles");

    let set_open = |open| ToolTip::set_is_open(&tool_tip, open).expect("IsOpen");
    let popups = |host: &HeadlessHost| VisualTreeHelper::get_open_popups(host.content_root()).len();
    let opacity = || {
        let root = Control::get_template_child(&tool_tip, "LayoutRoot").expect("LayoutRoot");
        let of_the_app = root.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY));
        assert_eq!(of_the_app, Value::F64(1.0), "Opacity stays");
        UIElement::visual(&root).opacity()
    };
    let is_between = |value: f32| value > 0.05 && value < 0.95;

    for round in 0..3u32 {
        // The last tooltip is hidden before it closes: it still has to end (T-14-17).
        let is_seen = round < 2;
        set_open(true);
        host.pump_frames(5).expect("80 ms");
        assert!(is_between(opacity()), "round {round}, opening: {}", opacity());
        host.pump_frames(10).expect("250 ms");
        assert_eq!((opacity(), popups(&host)), (1.0, 1), "round {round}: open");
        if !is_seen {
            set(&tool_tip, PROP_UIELEMENT_VISIBILITY, Value::Enum(1));
        }

        set_open(false);
        host.pump_frames(6).expect("100 ms");
        assert_eq!((popups(&host), TOOL_TIPS_CLOSED.get()), (1, round), "round {round}: it fades");
        assert!(!is_seen || is_between(opacity()), "round {round}, closing: {}", opacity());
        host.pump_frames(9).expect("250 ms");
        assert_eq!((popups(&host), TOOL_TIPS_CLOSED.get()), (0, round + 1), "round {round}: closed");
        host.pump_frames(20).expect("more time");
        assert_eq!(TOOL_TIPS_CLOSED.get(), round + 1, "round {round}: Closed comes once");
    }

    // Animations off (D-09): both are at their end at once.
    set(&tool_tip, PROP_UIELEMENT_VISIBILITY, Value::Enum(0));
    ScrollBar::set_animations_enabled(false);
    set_open(true);
    host.pump_frames(1).expect("one frame");
    assert_eq!((opacity(), popups(&host)), (1.0, 1), "animations off: open");
    set_open(false);
    assert_eq!((popups(&host), TOOL_TIPS_CLOSED.get()), (0, 4), "animations off: closed");
    ScrollBar::set_animations_enabled(true);
}

#[test]
fn a_tool_tip_fades_in_and_out() {
    check_that_a_tool_tip_fades(&uno_theme_fluent::install().expect("Fluent theme install"));
}

#[cfg(feature = "compiled")]
#[test]
fn a_tool_tip_of_the_compiled_theme_fades_in_and_out() {
    check_that_a_tool_tip_fades(&uno_theme_fluent::install_compiled(uno_theme_fluent::compiled::ALL));
}

// ---- the ComboBox's list ----

/// `new ComboBox { ItemsSource = "abcdef".ToArray() }`, with the placeholder of the caller.
fn combo_box(placeholder: &str) -> Element {
    let combo = ComboBox::create();
    ComboBox::set_placeholder_text(&combo, placeholder).expect("PlaceholderText");
    combo
}

fn set_letters(combo: &Element) {
    let letters = ItemCollection::create();
    for letter in ["a", "b", "c", "d", "e", "f"] {
        ItemCollection::append(&letters, Value::Str(letter.into()));
    }
    ItemsControl::set_items_source(combo, Value::Object(letters)).expect("ItemsSource");
}

/// `ContainerFromIndex(1)` of the open list.
fn open_list(host: &mut HeadlessHost, combo: &Element) -> Element {
    ComboBox::set_is_drop_down_open(combo, true).expect("IsDropDownOpen");
    host.run_until_idle().expect("idle");
    ItemsControl::container_from_index(combo, 1).expect("the second item")
}

fn close_list(host: &mut HeadlessHost, combo: &Element) {
    ComboBox::set_is_drop_down_open(combo, false).expect("IsDropDownOpen");
    host.run_until_idle().expect("idle");
}

/// The `AcrylicBrush.FallbackColor` behind the open list, with the brush's opacity.
fn list_background(combo: &Element) -> Color {
    let popup = Control::get_template_child(combo, "Popup").expect("Popup");
    let border = Popup::child(&popup).expect("the border of the list");
    let brush = object(&border, PROP_BORDER_BACKGROUND);
    assert_eq!(brush.type_index(), TypeIndex(TYPE_ACRYLICBRUSH));
    let fallback = brush.get_value(PropertyIndex(PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR));
    let opacity = brush.get_value(PropertyIndex(PROP_BRUSH_OPACITY));
    match (fallback, opacity) {
        (Value::Struct(StructValue::Color(color)), Value::F64(opacity)) => Color {
            a: (f64::from(color.a) * opacity) as u8,
            ..color
        },
        other => panic!("FallbackColor and Opacity, got {other:?}"),
    }
}

/// The end of `SplitOpenThemeAnimation` (SplitOpenThemeAnimation_Partial.h): the text of the box is
/// at a half while its list is open, and whole again in the first frame after the close.
#[test]
fn the_text_of_a_combo_box_is_at_half_while_its_list_is_open() {
    let combo = combo_box("choose");
    set_letters(&combo);
    let mut host = show(&combo);
    let opacity = || {
        ["ContentPresenter", "PopupBorder"].map(|part| {
            let part = Control::get_template_child(&combo, part).expect("a part");
            UIElement::visual(&part).opacity()
        })
    };
    assert_eq!(opacity()[0], 1.0, "never opened");
    for round in 0..3 {
        open_list(&mut host, &combo);
        host.pump_frames(20).expect("frames");
        assert_eq!(opacity(), [0.5, 1.0], "round {round}: open");
        ComboBox::set_is_drop_down_open(&combo, false).expect("IsDropDownOpen");
        host.pump_frames(1).expect("one frame");
        assert_eq!(opacity()[0], 1.0, "round {round}: closed");
    }
}

#[test]
fn when_combo_box_theme_changes_at_runtime_dropdown_updates() {
    let combo = combo_box("");
    set_letters(&combo);
    let (mut host, harness) = show_in_harness(&combo);
    set_theme(&mut host, &harness, DARK);
    let item = open_list(&mut host, &combo);
    assert_eq!(
        solid_color(&item, PROP_CONTROL_FOREGROUND),
        Some(WHITE),
        "ComboBox item foreground should be white in dark theme"
    );
}

#[test]
fn when_combo_box_theme_changed() {
    let combo = combo_box("combo");
    let (mut host, harness) = show_in_harness(&combo);
    set_letters(&combo);
    set_theme(&mut host, &harness, DARK);
    let item = open_list(&mut host, &combo);
    assert_eq!(solid_color(&item, PROP_CONTROL_FOREGROUND), Some(WHITE));
    assert_eq!(list_background(&combo), argb(255, 44, 44, 44));
}

#[test]
fn when_combo_box_theme_changed_after_first_open() {
    use_application_theme(APPLICATION_THEME_LIGHT);
    let combo = combo_box("combo");
    let (mut host, harness) = show_in_harness(&combo);
    set_letters(&combo);
    let item = open_list(&mut host, &combo);
    assert_eq!(
        solid_color(&item, PROP_CONTROL_FOREGROUND),
        Some(argb(228, 0, 0, 0))
    );
    assert_eq!(list_background(&combo), argb(255, 249, 249, 249));
    close_list(&mut host, &combo);

    set_theme(&mut host, &harness, DARK);
    let item = open_list(&mut host, &combo);
    assert_eq!(solid_color(&item, PROP_CONTROL_FOREGROUND), Some(WHITE));
    assert_eq!(list_background(&combo), argb(255, 44, 44, 44));
}

#[test]
fn when_cb_fluent_and_theme_changed() {
    let combo = combo_box("Select...");
    let numbers = ItemCollection::create();
    for number in [1, 2, 3] {
        ItemCollection::append(&numbers, Value::I32(number));
    }
    ItemsControl::set_items_source(&combo, Value::Object(numbers)).expect("ItemsSource");
    let (mut host, harness) = show_in_harness(&combo);
    let placeholder = Control::get_template_child(&combo, "PlaceholderTextBlock").expect("the placeholder");
    assert_eq!(placeholder.type_index(), TypeIndex(TYPE_TEXTBLOCK));
    let color = || solid_color(&placeholder, PROP_TEXTBLOCK_FOREGROUND);
    let light = argb(0x9E, 0, 0, 0);

    assert_eq!(color(), Some(light));
    set_theme(&mut host, &harness, DARK);
    assert_eq!(color(), Some(argb(0xC5, 255, 255, 255)));
    set_theme(&mut host, &harness, LIGHT);
    assert_eq!(color(), Some(light));
}

// ---- the text box of an editable ComboBox ----

fn editable_combo_box() -> Element {
    let combo = ComboBox::create();
    set(&combo, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(150.0));
    ComboBox::set_is_editable(&combo, true).expect("IsEditable");
    combo
}

fn editable_text(combo: &Element) -> Element {
    Control::get_template_child(combo, "EditableText").expect("EditableText")
}

/// Focuses `element`. The caret blinks, so the window does not get idle any more.
fn focus(host: &mut HeadlessHost, element: &Element) {
    assert!(UIElement::focus(element, FocusState::Programmatic), "Focus");
    host.pump_frames(20).expect("frames");
}

/// The colour of the `BorderElement` behind the text.
fn text_box_background(text_box: &Element) -> Option<Color> {
    let border = Control::get_template_child(text_box, "BorderElement").expect("BorderElement");
    solid_color(&border, PROP_BORDER_BACKGROUND)
}

/// Sets the text to 888 and returns the colour of the block that shows it.
fn shown_text_color(host: &mut HeadlessHost, text_box: &Element) -> Color {
    TextBox::set_text(text_box, "888").expect("Text");
    host.pump_frames(20).expect("frames");
    let block = descendant(text_box, &|element| {
        element.type_index() == TypeIndex(TYPE_TEXTBLOCK)
            && TextBlock::text(element) == Value::Str("888".into())
    })
    .expect("the text display block");
    solid_color(&block, PROP_TEXTBLOCK_FOREGROUND).expect("a SolidColorBrush")
}

#[test]
fn when_editable_combo_box_focused_in_dark_theme_text_is_light() {
    use_application_theme(APPLICATION_THEME_DARK);
    let combo = editable_combo_box();
    let mut host = show(&combo);
    let text_box = editable_text(&combo);
    focus(&mut host, &text_box);
    let color = shown_text_color(&mut host, &text_box);
    assert_eq!(
        text_box_background(&text_box),
        Some(DARK_FOCUSED_BACKGROUND)
    );
    assert!(is_light(color), "Focused text should be light: {color:?}");
}

/// An app that starts dark. Upstream switches the theme and then clears each element's own theme
/// through an internal call; here the settings are dark before the page exists, so the theme
/// never changes while the page is up.
#[test]
fn when_editable_combo_box_focused_in_dark_theme_without_theme_walk_text_is_light() {
    let mut host = HeadlessHost::new(800.0, 600.0, 1.0).expect("headless host");
    install_system_settings(Arc::new(FixedSystemSettings::dark()));
    support::install_fluent();
    let combo = editable_combo_box();
    host.set_content(combo.clone()).expect("content");
    host.run_until_idle().expect("the page settles");

    let text_box = editable_text(&combo);
    focus(&mut host, &text_box);
    let color = shown_text_color(&mut host, &text_box);
    assert_eq!(
        text_box_background(&text_box),
        Some(DARK_FOCUSED_BACKGROUND)
    );
    assert!(is_light(color), "Focused text should be light: {color:?}");
}

#[test]
fn when_editable_combo_box_refocused_in_dark_theme_text_is_light() {
    use_application_theme(APPLICATION_THEME_DARK);
    let combo = editable_combo_box();
    let other = Button::create();
    ContentControl::set_content(&other, Value::Str("Other".into())).expect("Content");
    let root = StackPanel::create();
    append_child(&root, &combo);
    append_child(&root, &other);
    let mut host = show(&root);
    let text_box = editable_text(&combo);
    for element in [&text_box, &other, &text_box] {
        focus(&mut host, element);
    }
    let color = shown_text_color(&mut host, &text_box);
    assert_eq!(
        text_box_background(&text_box),
        Some(DARK_FOCUSED_BACKGROUND)
    );
    assert!(is_light(color), "Refocused text should be light: {color:?}");
}

#[test]
fn when_editable_combo_box_focused_in_dark_theme_content_element_foreground_is_light() {
    use_application_theme(APPLICATION_THEME_DARK);
    let combo = editable_combo_box();
    let mut host = show(&combo);
    let text_box = editable_text(&combo);
    focus(&mut host, &text_box);
    assert_eq!(
        text_box_background(&text_box),
        Some(DARK_FOCUSED_BACKGROUND)
    );
    let content = Control::get_template_child(&text_box, "ContentElement").expect("ContentElement");
    let color = solid_color(&content, PROP_CONTROL_FOREGROUND).expect("a SolidColorBrush");
    assert!(
        is_light(color),
        "Focused ContentElement foreground should be light: {color:?}"
    );
}

/// Upstream asserts only the last line. It also reads the brushes of a `BackgroundElement`, which
/// this template does not have, and of `BorderElement`, but does not compare them.
#[test]
fn when_page_theme_changes_text_box_focused_border_brush_updates() {
    let text_box = TextBox::create();
    set(&text_box, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(150.0));
    let panel = StackPanel::create();
    append_child(&panel, &text_box);
    let page = Page::create();
    set(
        &page,
        PROP_USERCONTROL_CONTENT,
        Value::Object(panel.clone()),
    );
    let frame = sized(Frame::create(), 200.0);
    let mut host = show(&frame);
    ContentControl::set_content(&frame, Value::Object(page.clone())).expect("Frame.Content");
    host.run_until_idle().expect("the page settles");

    let look = |host: &mut HeadlessHost| {
        focus(host, &text_box);
        let border =
            Control::get_template_child(&text_box, "BorderElement").expect("BorderElement");
        assert!(
            matches!(
                border.get_value(PropertyIndex(PROP_BORDER_BORDERBRUSH)),
                Value::Object(_)
            ),
            "BorderElement.BorderBrush"
        );
        text_box_background(&text_box)
    };
    let light = look(&mut host);
    assert!(VisualStateManager::go_to_state(&text_box, "Normal", false));
    host.pump_frames(20).expect("frames");

    set(
        &page,
        PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
        Value::Enum(DARK),
    );
    host.pump_frames(20).expect("frames");
    let dark = look(&mut host);
    assert!(light.is_some() && dark.is_some());
    assert_ne!(light, dark, "the background of the focused TextBox");
    assert_eq!(
        theme_of(&text_box),
        DARK,
        "TextBox should have Dark theme after Page.RequestedTheme change"
    );
}

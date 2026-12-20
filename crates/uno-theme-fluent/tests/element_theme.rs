//! Given_ElementTheme rows that run Fluent-styled controls built in code (G4, A11Y-02): Fluent
//! Button/CheckBox/NumberBox brushes and visual states re-resolve after a `RequestedTheme` or root
//! theme change.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (NotifyThemeChangedCore)
//!   winui@14364e6c src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp (RefreshAllAppliedPropertySetters)
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentControl, ContentRoot, Control, VisualStateManager, update_layout};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_CONTENTPRESENTER_BACKGROUND, PROP_CONTENTPRESENTER_FOREGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_FRAMEWORKELEMENT_WIDTH,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_types::{Color, SizeF};

extern "C" fn noop(_: *mut c_void) {}

/// A live headless window with the Fluent theme merged into the application resources, as in
/// every WinUI 3 app's `App.xaml`. The application theme is Light (`UseApplicationLightTheme`).
struct Window {
    queue: DispatcherQueue,
    root: Rc<ContentRoot>,
}

impl Window {
    fn new() -> Window {
        let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
        let resources = Application::resources();
        if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
            ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
        }
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let root = Rc::new(ContentRoot::new());
        root.set_size(SizeF { width: 800.0, height: 600.0 });
        root.set_rasterization_scale(1.0);
        Window { queue, root }
    }

    /// `WindowContent = content`, then `WaitForLoaded`/`WaitForIdle`.
    fn load(&self, content: &Strong<DependencyObject>) {
        self.root.set_root_visual(Some(content.clone())).expect("root visual");
        self.idle();
    }

    fn idle(&self) {
        for _ in 0..3 {
            update_layout(&self.root).expect("layout");
            self.queue.pump(0).expect("pump");
        }
    }
}

const DEFAULT: i64 = 0;
const LIGHT: i64 = 1;
const DARK: i64 = 2;

fn set_requested_theme(element: &DependencyObject, theme: i64) {
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(theme)).expect("RequestedTheme");
}

fn sized(element: Strong<DependencyObject>, width: f64, height: f64) -> Strong<DependencyObject> {
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width)).expect("Width");
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(height)).expect("Height");
    element
}

fn add_child(panel: &DependencyObject, child: &Strong<DependencyObject>) {
    let children = uno_element::Panel::children(panel).expect("Children");
    uno_element::UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
}

/// `new Button { Content = text }`.
fn button(text: &str) -> Strong<DependencyObject> {
    let button = uno_element::Button::create();
    ContentControl::set_content(&button, Value::Str(text.into())).expect("Content");
    button
}

/// `button.FindVisualChildByName("ContentPresenter") as ContentPresenter`.
fn content_presenter(control: &DependencyObject) -> Strong<DependencyObject> {
    Control::get_template_child(control, "ContentPresenter").expect("Button should have a ContentPresenter template child")
}

/// `(element.<property> as SolidColorBrush)?.Color`.
fn brush_color(element: &DependencyObject, property: u32) -> Option<Color> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => uno_props::SolidColorBrush::color(&brush),
        _ => None,
    }
}

/// Uno `When_Theme_Changes_Button_Normal_Foreground_Updates`: a Fluent Button's Normal
/// ContentPresenter foreground follows its parent's RequestedTheme change.
#[test]
fn when_theme_changes_button_normal_foreground_updates() {
    let window = Window::new();
    let root = sized(uno_element::StackPanel::create(), 200.0, 200.0);
    let button = button("Test");
    add_child(&root, &button);
    window.load(&root);

    let presenter = content_presenter(&button);
    let default_fg = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND);
    set_requested_theme(&root, DARK);
    window.idle();
    let dark_fg = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND);

    assert!(default_fg.is_some(), "Should have foreground in Default theme");
    assert!(dark_fg.is_some(), "Should have foreground in Dark theme");
    assert_ne!(default_fg, dark_fg, "Button normal foreground should change. Default={default_fg:?}, Dark={dark_fg:?}");
}



fn go_to_state(control: &Strong<DependencyObject>, state: &str, window: &Window) {
    assert!(VisualStateManager::go_to_state(control, state, false), "GoToState({state})");
    window.idle();
}

/// `new StackPanel { Width = 200, Height = 200, RequestedTheme = theme }` holding one Button.
fn panel_with_button(theme: Option<i64>, text: &str) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = sized(uno_element::StackPanel::create(), 200.0, 200.0);
    if let Some(theme) = theme {
        set_requested_theme(&root, theme);
    }
    let button = button(text);
    add_child(&root, &button);
    (root, button)
}

/// Uno `When_Theme_Changes_Then_Enter_VisualState_Uses_New_Theme`: entering PointerOver after a
/// Light -> Dark change uses the Dark key frames.
#[test]
fn when_theme_changes_then_enter_visual_state_uses_new_theme() {
    let window = Window::new();
    let (root, button) = panel_with_button(Some(LIGHT), "Test Button");
    window.load(&root);
    go_to_state(&button, "PointerOver", &window);
    let presenter = content_presenter(&button);
    let light_bg = brush_color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND);
    go_to_state(&button, "Normal", &window);
    set_requested_theme(&root, DARK);
    window.idle();
    go_to_state(&button, "PointerOver", &window);
    let dark_bg = brush_color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND);
    assert!(light_bg.is_some(), "Should have background in Light PointerOver");
    assert!(dark_bg.is_some(), "Should have background in Dark PointerOver");
    assert_ne!(light_bg, dark_bg, "Entering PointerOver after theme change should use new theme resources");
}

/// Uno `When_Theme_Changes_Active_VisualState_Background_Reapplies`: the active PointerOver
/// background re-applies on a theme change, without a new GoToState.
#[test]
fn when_theme_changes_active_visual_state_background_reapplies() {
    let window = Window::new();
    let (root, button) = panel_with_button(Some(LIGHT), "Test Button");
    window.load(&root);
    go_to_state(&button, "PointerOver", &window);
    let presenter = content_presenter(&button);
    let before = brush_color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND);
    set_requested_theme(&root, DARK);
    window.idle();
    let after = brush_color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND);
    assert!(before.is_some(), "ContentPresenter should have background in Light PointerOver");
    assert!(after.is_some(), "ContentPresenter should have background in Dark PointerOver");
    assert_ne!(before, after, "Active PointerOver background should change on theme switch");
}

/// Uno `When_Theme_Changes_Active_VisualState_Foreground_Reapplies`.
#[test]
fn when_theme_changes_active_visual_state_foreground_reapplies() {
    let window = Window::new();
    let (root, button) = panel_with_button(Some(LIGHT), "Test Button");
    window.load(&root);
    go_to_state(&button, "PointerOver", &window);
    let presenter = content_presenter(&button);
    let before = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND);
    set_requested_theme(&root, DARK);
    window.idle();
    let after = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND);
    assert!(before.is_some(), "ContentPresenter should have foreground in Light PointerOver");
    assert!(after.is_some(), "ContentPresenter should have foreground in Dark PointerOver");
    assert_ne!(before, after, "Active PointerOver foreground should change on theme switch");
}

/// Uno `When_Grandparent_RequestedTheme_Changes_Button_Foreground_Updates`: buttons nested
/// several levels below the RequestedTheme element all switch foreground.
#[test]
fn when_grandparent_requested_theme_changes_button_foreground_updates() {
    let window = Window::new();
    let outer = sized(uno_element::StackPanel::create(), 300.0, 300.0);
    let middle = uno_element::Grid::create();
    let inner = uno_element::StackPanel::create();
    inner
        .set_value(PropertyIndex(uno_meta::tables::PROP_STACKPANEL_ORIENTATION), Value::Enum(1))
        .expect("Orientation Horizontal");
    let buttons: Vec<_> = ["Button1", "Button2", "Button3"].iter().map(|text| button(text)).collect();
    for button in &buttons {
        add_child(&inner, button);
    }
    add_child(&middle, &inner);
    add_child(&outer, &middle);
    window.load(&outer);

    let cp1 = content_presenter(&buttons[0]);
    let cp3 = content_presenter(&buttons[2]);
    let default1 = brush_color(&cp1, PROP_CONTENTPRESENTER_FOREGROUND);
    let default3 = brush_color(&cp3, PROP_CONTENTPRESENTER_FOREGROUND);
    set_requested_theme(&outer, DARK);
    window.idle();
    let dark1 = brush_color(&cp1, PROP_CONTENTPRESENTER_FOREGROUND);
    let dark3 = brush_color(&cp3, PROP_CONTENTPRESENTER_FOREGROUND);
    assert_ne!(default1, dark1, "Button1 foreground should change from {default1:?}, got {dark1:?}");
    assert_ne!(default3, dark3, "Button3 foreground should change from {default3:?}, got {dark3:?}");
}

/// Uno `When_Theme_Default_To_Dark_Button_PointerOver_Updates`: a Default-theme panel switched to
/// Dark updates the active PointerOver background.
#[test]
fn when_theme_default_to_dark_button_pointer_over_updates() {
    let window = Window::new();
    let (root, button) = panel_with_button(None, "Test Button");
    window.load(&root);
    go_to_state(&button, "PointerOver", &window);
    let presenter = content_presenter(&button);
    let default_bg = brush_color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND);
    set_requested_theme(&root, DARK);
    window.idle();
    let dark_bg = brush_color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND);
    assert!(default_bg.is_some(), "Should have background in Default PointerOver");
    assert!(dark_bg.is_some(), "Should have background in Dark PointerOver");
    assert_ne!(default_bg, dark_bg, "PointerOver background should change from Default to Dark");
}

/// Uno `When_Storyboard_VisualState_After_Element_Theme_Change`: the PointerOver storyboard's
/// ObjectAnimationUsingKeyFrames value differs between a Light and a Dark Border container.
#[test]
fn when_storyboard_visual_state_after_element_theme_change() {
    use uno_meta::tables::PROP_BORDER_CHILD;
    let window = Window::new();
    let container = uno_element::Border::create();
    set_requested_theme(&container, LIGHT);
    let button = sized(button("Test"), 120.0, 40.0);
    container.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(button.clone())).expect("Child");
    window.load(&container);
    // The first ContentPresenter below the Button (breadth-first) is the template root.
    let presenter = uno_element::VisualTreeHelper::get_child(&button, 0).expect("a ContentPresenter in the template");
    assert!(presenter.ptr_eq(&content_presenter(&button)));

    go_to_state(&button, "PointerOver", &window);
    let light = brush_color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND).expect("SolidColorBrush background in PointerOver");
    go_to_state(&button, "Normal", &window);
    set_requested_theme(&container, DARK);
    window.idle();
    go_to_state(&button, "PointerOver", &window);
    let dark = brush_color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND).expect("SolidColorBrush background in Dark PointerOver");
    assert_ne!(light, dark, "Button PointerOver background should differ between themes");
}

/// The SamplesApp root cycle: a Border root goes Dark -> Default, then fresh content is set.
fn cycled_app_root(window: &Window, size: f64) -> Strong<DependencyObject> {
    let app_root = sized(uno_element::Border::create(), size, size);
    window.load(&app_root);
    set_requested_theme(&app_root, DARK);
    window.idle();
    set_requested_theme(&app_root, DEFAULT);
    window.idle();
    app_root
}

fn set_child(border: &DependencyObject, child: &Strong<DependencyObject>, window: &Window) {
    border
        .set_value(PropertyIndex(uno_meta::tables::PROP_BORDER_CHILD), Value::Object(child.clone()))
        .expect("Child");
    window.idle();
}

/// Uno `When_RootTheme_Cycles_Then_Element_RequestedTheme_Dark_Button_Foreground_Updates`: after a
/// root Dark -> Default cycle, an element-level Dark theme still updates the Button foreground.
#[test]
fn when_root_theme_cycles_then_element_requested_theme_dark_button_foreground_updates() {
    let window = Window::new();
    let app_root = cycled_app_root(&window, 400.0);
    let page = sized(uno_element::StackPanel::create(), 400.0, 300.0);
    let buttons_panel = uno_element::StackPanel::create();
    buttons_panel
        .set_value(PropertyIndex(uno_meta::tables::PROP_STACKPANEL_ORIENTATION), Value::Enum(1))
        .expect("Orientation Horizontal");
    let button1 = button("Local Default");
    add_child(&buttons_panel, &button1);
    add_child(&buttons_panel, &button("Local Dark"));
    add_child(&buttons_panel, &button("Parent Dark"));
    add_child(&page, &buttons_panel);
    set_child(&app_root, &page, &window);

    let cp1 = content_presenter(&button1);
    let light = brush_color(&cp1, PROP_CONTENTPRESENTER_FOREGROUND).expect("Button should have SolidColorBrush foreground");
    assert!(light.r < 128, "Before theme change, button foreground should be dark (Light theme). Got R={}", light.r);
    set_requested_theme(&page, DARK);
    window.idle();
    let dark = brush_color(&cp1, PROP_CONTENTPRESENTER_FOREGROUND).expect("foreground after theme change");
    assert!(dark.r > 128, "After element RequestedTheme=Dark (post root cycle), foreground should be light. Got {dark:?}");
}

/// Uno `When_RootTheme_Cycles_Then_Element_Dark_PointerOver_Uses_Correct_Theme`.
#[test]
fn when_root_theme_cycles_then_element_dark_pointer_over_uses_correct_theme() {
    let window = Window::new();
    let app_root = cycled_app_root(&window, 300.0);
    let (page, button) = panel_with_button(None, "Test Button");
    set_child(&app_root, &page, &window);
    set_requested_theme(&page, DARK);
    window.idle();
    let presenter = content_presenter(&button);
    go_to_state(&button, "PointerOver", &window);
    let fg = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND).expect("foreground in PointerOver");
    assert!(fg.r > 128, "PointerOver foreground after element Dark theme (post root cycle) should be light. Got {fg:?}");
}

/// Uno `When_RootTheme_Cycles_Then_Element_Dark_PointerExit_Restores_Correct_Foreground`.
#[test]
fn when_root_theme_cycles_then_element_dark_pointer_exit_restores_correct_foreground() {
    let window = Window::new();
    let app_root = cycled_app_root(&window, 300.0);
    let (page, button) = panel_with_button(None, "Test");
    set_child(&app_root, &page, &window);
    set_requested_theme(&page, DARK);
    window.idle();
    let presenter = content_presenter(&button);
    let before = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND).expect("foreground before hover");
    go_to_state(&button, "PointerOver", &window);
    go_to_state(&button, "Normal", &window);
    let after = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND).expect("foreground after hover exit");
    assert!(before.r > 128, "Before hover, foreground should be light (Dark theme). Got {before:?}");
    assert!(after.r > 128, "After hover exit, foreground should be light (Dark theme). Got {after:?}");
    assert_eq!(before, after, "Foreground should be consistent before and after hover");
}

fn average(color: Color) -> u32 {
    (u32::from(color.r) + u32::from(color.g) + u32::from(color.b)) / 3
}

/// Uno `When_CheckBox_In_Dark_Theme_Foreground_Stays_Correct_After_PointerOver`: the
/// UncheckedPointerOver -> UncheckedNormal storyboards resolve with the Dark element theme.
#[test]
fn when_check_box_in_dark_theme_foreground_stays_correct_after_pointer_over() {
    use uno_meta::tables::PROP_BORDER_CHILD;
    let window = Window::new();
    let container = sized(uno_element::Border::create(), 300.0, 300.0);
    set_requested_theme(&container, DARK);
    let check_box = uno_element::buttons::CheckBox::create();
    ContentControl::set_content(&check_box, Value::Str("Accept terms".into())).expect("Content");
    container.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(check_box.clone())).expect("Child");
    window.load(&container);

    let presenter = Control::get_template_child(&check_box, "ContentPresenter").expect("CheckBox ContentPresenter");
    let initial = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND).expect("initial foreground");
    assert!(average(initial) > 128, "Initial foreground in Dark theme should be light. Got {initial:?}");
    go_to_state(&check_box, "UncheckedPointerOver", &window);
    let hover = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND).expect("hover foreground");
    assert!(average(hover) > 128, "Hover foreground in Dark theme should be light. Got {hover:?}");
    go_to_state(&check_box, "UncheckedNormal", &window);
    let after = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND).expect("foreground after hover exit");
    assert!(average(after) > 128, "After hover exit, foreground in Dark theme should be light. Got {after:?}");
    assert_eq!(initial, after, "Foreground should be consistent before and after hover");
}

/// Uno `When_Checked_CheckBox_In_Dark_Theme_Has_Correct_Fill`: a checked CheckBox's
/// NormalRectangle fill matches `CheckBoxCheckBackgroundFillChecked` of its own element theme.
#[test]
fn when_checked_check_box_in_dark_theme_has_correct_fill() {
    use uno_meta::tables::{PROP_BORDER_BACKGROUND, PROP_SHAPE_FILL};
    use uno_styling::framework_theming::{FixedSystemSettings, clear_system_settings, install_system_settings};
    install_system_settings(std::sync::Arc::new(FixedSystemSettings::light()));
    let window = Window::new();
    let root = uno_xaml::XamlReader::load(
        r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Width="600" Height="300">
            <Grid.ColumnDefinitions>
                <ColumnDefinition Width="*" />
                <ColumnDefinition Width="*" />
            </Grid.ColumnDefinitions>
            <Border Grid.Column="0" RequestedTheme="Light">
                <StackPanel>
                    <CheckBox x:Name="lightCb" Content="Light check" IsChecked="True" />
                    <Border x:Name="lightAccentRef" Background="{ThemeResource CheckBoxCheckBackgroundFillChecked}" Width="10" Height="10" />
                </StackPanel>
            </Border>
            <Border Grid.Column="1" RequestedTheme="Dark">
                <StackPanel>
                    <CheckBox x:Name="darkCb" Content="Dark check" IsChecked="True" />
                    <Border x:Name="darkAccentRef" Background="{ThemeResource CheckBoxCheckBackgroundFillChecked}" Width="10" Height="10" />
                </StackPanel>
            </Border>
        </Grid>"#,
        None,
    )
    .expect("XamlReader.Load");
    window.load(&root);
    let find = |name: &str| uno_props::namescope::find_name(&root, name).unwrap_or_else(|| panic!("{name}"));
    let light_rect = Control::get_template_child(&find("lightCb"), "NormalRectangle").expect("Light NormalRectangle");
    let dark_rect = Control::get_template_child(&find("darkCb"), "NormalRectangle").expect("Dark NormalRectangle");
    let light_fill = brush_color(&light_rect, PROP_SHAPE_FILL).expect("Light NormalRectangle.Fill SolidColorBrush");
    let dark_fill = brush_color(&dark_rect, PROP_SHAPE_FILL).expect("Dark NormalRectangle.Fill SolidColorBrush");
    let light_expected = brush_color(&find("lightAccentRef"), PROP_BORDER_BACKGROUND).expect("Light CheckBoxCheckBackgroundFillChecked");
    let dark_expected = brush_color(&find("darkAccentRef"), PROP_BORDER_BACKGROUND).expect("Dark CheckBoxCheckBackgroundFillChecked");
    clear_system_settings();
    assert_eq!(light_expected, light_fill, "Light CheckBox fill should match CheckBoxCheckBackgroundFillChecked");
    assert_eq!(dark_expected, dark_fill, "Dark CheckBox fill should match CheckBoxCheckBackgroundFillChecked");
    assert_ne!(light_fill, dark_fill, "Light and Dark fills should differ (different theme dictionaries)");
}

/// Uno `When_NumberBox_Focused_In_Dark_Theme_Text_Is_Light` (issue 24021): under a Dark
/// application theme the focused NumberBox InputBox resolves the Dark `TextControlBackgroundFocused`
/// and its display text block is light.
#[test]
fn when_number_box_focused_in_dark_theme_text_is_light() {
    use uno_element::text_editing::NumberBox;
    use uno_element::{FocusState, UIElement};
    use uno_meta::tables::{PROP_BORDER_BACKGROUND, PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_TEXT};
    let window = Window::new();
    Application::set_requested_theme(1).expect("UseApplicationDarkTheme");
    let number_box = NumberBox::create();
    number_box.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(150.0)).expect("Width");
    NumberBox::set_value(&number_box, 888.0).expect("Value");
    window.load(&number_box);

    let input = NumberBox::text_box(&number_box).expect("InputBox should exist in the NumberBox template");
    assert!(UIElement::focus(&input, FocusState::Programmatic));
    window.idle();

    let border = Control::get_template_child(&input, "BorderElement").expect("BorderElement");
    assert_eq!(
        brush_color(&border, PROP_BORDER_BACKGROUND),
        Some(Color { a: 0xB3, r: 0x1E, g: 0x1E, b: 0x1E }),
        "BorderElement should carry the dark TextControlBackgroundFocused value (#B31E1E1E)"
    );
    let display = find_descendant(&input, &|element| {
        matches!(element.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str(text) if &*text == "888")
            && element.type_index() == uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_TEXTBLOCK)
    })
    .expect("The text display block should exist in the TextBox visual tree");
    let foreground = brush_color(&display, PROP_TEXTBLOCK_FOREGROUND).expect("display block Foreground SolidColorBrush");
    Application::set_requested_theme(0).expect("restore Light");
    assert!(average(foreground) > 200, "Focused NumberBox text should be light in dark theme, but was {foreground:?}");
}

fn find_descendant(root: &DependencyObject, matches: &dyn Fn(&DependencyObject) -> bool) -> Option<Strong<DependencyObject>> {
    for index in 0..uno_element::VisualTreeHelper::get_children_count(root) as i32 {
        let child = uno_element::VisualTreeHelper::get_child(root, index)?;
        if matches(&child) {
            return Some(child);
        }
        if let Some(found) = find_descendant(&child, matches) {
            return Some(found);
        }
    }
    None
}

// ---- Given_FrameworkElement_ThemeResources / Given_ToolTip: theme changes while detached ------

/// The runtime-test harness: `WindowHelper.WindowContent` sits inside the harness's own root
/// (`XamlRoot.Content`), on which `ThemeHelper.UseDarkTheme` sets `RequestedTheme = Dark`.
fn harness_root(window: &Window) -> Strong<DependencyObject> {
    let root = uno_element::Border::create();
    window.load(&root);
    root
}

fn set_window_content(harness: &DependencyObject, content: Option<&Strong<DependencyObject>>, window: &Window) {
    let value = content.map_or(Value::Null, |content| Value::Object(content.clone()));
    harness.set_value(PropertyIndex(uno_meta::tables::PROP_BORDER_CHILD), value).expect("WindowContent");
    window.idle();
}

const WHITE: Color = Color { a: 255, r: 255, g: 255, b: 255 };

/// Uno `When_Detached_From_Window_While_Theme_Changed`: a Button removed from the window while
/// the root switches to Dark takes the Dark Fluent foreground when it re-enters the tree.
#[test]
fn when_detached_from_window_while_theme_changed() {
    use uno_meta::tables::PROP_CONTROL_FOREGROUND;
    let window = Window::new();
    let harness = harness_root(&window);
    let sut = button("Ye button");
    set_window_content(&harness, Some(&sut), &window);
    assert_eq!(brush_color(&sut, PROP_CONTROL_FOREGROUND), Some(Color { a: 0xE4, r: 0, g: 0, b: 0 }));

    set_window_content(&harness, None, &window);
    set_requested_theme(&harness, DARK);
    window.idle();
    set_window_content(&harness, Some(&sut), &window);
    assert_eq!(brush_color(&sut, PROP_CONTROL_FOREGROUND), Some(WHITE));
}

/// Uno `When_Styled_And_Not_Loaded_While_Theme_Changed`: `ButtonUserControl` (a UserControl whose
/// Grid holds `MyButton`), created before the root switches to Dark and loaded after, shows the
/// Dark Fluent foreground.
#[test]
fn when_styled_and_not_loaded_while_theme_changed() {
    use uno_meta::tables::PROP_CONTROL_FOREGROUND;
    let window = Window::new();
    let harness = harness_root(&window);
    // ButtonUserControl.xaml (uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls),
    // without x:Class and the designer namespaces.
    let user_control = uno_xaml::XamlReader::load(
        r#"<UserControl xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                     xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <Grid>
                <Button x:Name="MyButton" Content="ButtonInUserControl" Margin="5" />
            </Grid>
        </UserControl>"#,
        None,
    )
    .expect("ButtonUserControl");
    let my_button = uno_props::namescope::find_name(&user_control, "MyButton").expect("MyButton");

    set_requested_theme(&harness, DARK);
    window.idle();
    set_window_content(&harness, Some(&user_control), &window);
    assert_eq!(brush_color(&my_button, PROP_CONTROL_FOREGROUND), Some(WHITE));
}

/// Uno `When_Switch_Theme_Fluent` (Given_ToolTip.cs): an open ToolTip's Fluent acrylic background
/// (`ToolTipBackground` -> `AcrylicInAppFillColorDefaultBrush`) has a light tint, and a dark one
/// after the root switches to Dark.
#[test]
fn when_switch_theme_fluent() {
    use uno_element::{AcrylicBrush, ToolTip, VisualTreeHelper, tool_tip_service};
    use uno_meta::tables::{PROP_CONTROL_BACKGROUND, PROP_TEXTBLOCK_TEXT};
    let window = Window::new();
    let harness = harness_root(&window);
    let text_block = uno_element::TextBlock::create();
    text_block.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), Value::Str("Test".into())).expect("Text");
    let sut = ToolTip::create();
    ContentControl::set_content(&sut, Value::Str("I'm a ToolTip!".into())).expect("Content");
    tool_tip_service::set_tool_tip(&text_block, Value::Object(sut.clone())).expect("SetToolTip");
    let stack_panel = uno_element::StackPanel::create();
    add_child(&stack_panel, &text_block);
    set_window_content(&harness, Some(&stack_panel), &window);

    ToolTip::set_is_open(&sut, true).expect("open");
    window.idle();
    let popups = VisualTreeHelper::get_open_popups(&window.root);
    let popup = popups.first().expect("an open popup");
    let Value::Object(child) = popup.get_value(PropertyIndex(uno_meta::tables::PROP_POPUP_CHILD)) else {
        panic!("popup child")
    };
    assert!(child.ptr_eq(&sut), "the popup hosts the ToolTip");
    let tint = || match sut.get_value(PropertyIndex(PROP_CONTROL_BACKGROUND)) {
        Value::Object(brush) => AcrylicBrush::tint_color(&brush),
        other => panic!("ToolTip background should be an AcrylicBrush, got {other:?}"),
    };
    let color = tint();
    assert!(color.r > 100 && color.g > 100 && color.b > 100, "Light tint {color:?}");

    set_requested_theme(&harness, DARK);
    window.idle();
    let color = tint();
    ToolTip::set_is_open(&sut, false).expect("close");
    assert!(color.r < 100 && color.g < 100 && color.b < 100, "Dark tint {color:?}");
}

//! NumberBox under the real Fluent styles (CTRL-02): the ported Uno rows that load a NumberBox
//! with its default template (and its `NumberBoxTextBoxStyle` InputBox) from the embedded corpus.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NumberBox/NumberBox.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/TextFormatting.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::text_editing::{NumberBox, TextBox};
use uno_element::{ContentRoot, Control, FocusState, UIElement, VisualTreeHelper, update_layout};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_CHILD, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_NUMBERBOX_PLACEHOLDERTEXT, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_TEXT,
    TYPE_TEXTBLOCK,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_types::SizeF;

extern "C" fn noop(_: *mut c_void) {}

/// A live headless window with the Fluent theme merged into the application resources.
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
        root.set_size(SizeF { width: 400.0, height: 300.0 });
        root.set_rasterization_scale(1.0);
        Window { queue, root }
    }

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

/// A Border with an explicit `RequestedTheme` (1 Light) hosting `child`.
fn themed_host(child: &Strong<DependencyObject>, theme: i64) -> Strong<DependencyObject> {
    let host = uno_element::Border::create();
    host.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(theme)).expect("RequestedTheme");
    host.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(300.0)).expect("Width");
    host.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(100.0)).expect("Height");
    host.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(child.clone())).expect("Child");
    host
}

fn find_text_block(root: &DependencyObject, matches: &dyn Fn(&DependencyObject) -> bool) -> Option<Strong<DependencyObject>> {
    for index in 0..VisualTreeHelper::get_children_count(root) as i32 {
        let child = VisualTreeHelper::get_child(root, index)?;
        if child.type_index() == TypeIndex(TYPE_TEXTBLOCK) && matches(&child) {
            return Some(child);
        }
        if let Some(found) = find_text_block(&child, matches) {
            return Some(found);
        }
    }
    None
}

fn foreground_argb(element: &DependencyObject) -> (u8, u8, u8, u8) {
    let Value::Object(brush) = element.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)) else {
        panic!("Foreground should be a brush");
    };
    let color = uno_props::SolidColorBrush::color(&brush).expect("SolidColorBrush");
    (color.a, color.r, color.g, color.b)
}

/// The Fluent NumberBox template end to end: the `InputBox` TextBox (with the nested
/// `NumberBoxTextBoxStyle`) is found, its placeholder takes the Light
/// `TextControlPlaceholderForeground` (#9E000000, as `When_NB_Fluent_And_Theme_Changed` asserts),
/// and `Value` reaches the display text block. `When_NumberBox_Focused_In_Dark_Theme_Text_Is_Light`
/// is ported in `element_theme.rs`.
#[test]
fn number_box_fluent_template_shows_value_and_light_placeholder() {
    let window = Window::new();
    let number_box = NumberBox::create();
    number_box
        .set_value(PropertyIndex(PROP_NUMBERBOX_PLACEHOLDERTEXT), Value::Str("Enter...".into()))
        .expect("PlaceholderText");
    window.load(&themed_host(&number_box, 1));
    let input = NumberBox::text_box(&number_box).expect("InputBox");
    let placeholder = Control::get_template_child(&input, "PlaceholderTextContentPresenter").expect("placeholder");
    assert_eq!(foreground_argb(&placeholder), (0x9E, 0x00, 0x00, 0x00), "Light placeholder");
    NumberBox::set_value(&number_box, 888.0).expect("Value");
    assert!(UIElement::focus(&input, FocusState::Programmatic));
    window.idle();
    assert_eq!(TextBox::text(&input), "888");
    let display = find_text_block(&input, &|block| {
        matches!(block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str(text) if &*text == "888")
    });
    assert!(display.is_some(), "the display text block shows the value");
}

fn text_is(block: &DependencyObject, text: &str) -> bool {
    matches!(block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str(value) if &*value == text)
}

/// Default text under the Fluent theme is 14px (`TextFormatting::CreateDefault`): a bare
/// TextBlock and the text block a Fluent Button's ContentPresenter creates for string content
/// both read FontSize 14, not the 11px metadata default.
#[test]
fn fluent_button_and_bare_text_block_text_is_14px() {
    let window = Window::new();
    let panel = uno_xaml::XamlReader::load(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
            <Button Content="Standard"/>
            <TextBlock Text="Bare"/>
        </StackPanel>"#,
        None,
    )
    .expect("XamlReader.Load");
    let host = themed_host(&panel, 1);
    window.load(&host);

    let label = find_text_block(&host, &|block| text_is(block, "Standard")).expect("the Button's label");
    assert_eq!(label.get_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE)), Value::F64(14.0), "Button label");
    let bare = find_text_block(&host, &|block| text_is(block, "Bare")).expect("the bare TextBlock");
    assert_eq!(bare.get_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE)), Value::F64(14.0), "bare TextBlock");
}

// ---- Given_ElementTheme: Fluent default text foreground (RES-06) -------------------------------

const DARK: i64 = 2;
const DEFAULT: i64 = 0;

fn set_requested_theme(element: &DependencyObject, theme: i64) {
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(theme)).expect("RequestedTheme");
}

fn sized(element: Strong<DependencyObject>, width: f64, height: f64) -> Strong<DependencyObject> {
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width)).expect("Width");
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(height)).expect("Height");
    element
}

fn text_block(text: &str) -> Strong<DependencyObject> {
    let block = uno_element::TextBlock::create();
    block.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), Value::Str(text.into())).expect("Text");
    block
}

fn border_with(child: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let border = sized(uno_element::Border::create(), 200.0, 200.0);
    border.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(child.clone())).expect("Child");
    border
}

fn add_child(panel: &DependencyObject, child: &Strong<DependencyObject>) {
    let children = uno_element::Panel::children(panel).expect("Children");
    uno_element::UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
}

/// `(textBlock.Foreground as SolidColorBrush)?.Color`.
fn foreground(element: &DependencyObject) -> Option<uno_types::Color> {
    match element.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)) {
        Value::Object(brush) => uno_props::SolidColorBrush::color(&brush),
        _ => None,
    }
}

/// Uno `When_ForceRefresh_Updates_Elements_With_Same_Theme`: a TextBlock in a Dark Border has
/// the Dark default text foreground (light) once loaded.
#[test]
fn when_force_refresh_updates_elements_with_same_theme() {
    let window = Window::new();
    let child = text_block("Test");
    let parent = border_with(&child);
    set_requested_theme(&parent, DARK);
    window.load(&parent);
    assert_eq!(uno_props::effective_theme(&child), uno_props::Theme::Dark);
    let dark = foreground(&child).expect("Should have foreground in Dark theme");
    assert!(dark.r > 128, "Dark theme foreground should be light. Got R={}", dark.r);
}

/// Uno `When_Freeze_Ordering_Foreground_Resolves_Correctly`: a TextBlock entering a Dark region
/// gets the Dark foreground immediately.
#[test]
fn when_freeze_ordering_foreground_resolves_correctly() {
    let window = Window::new();
    let block = text_block("Freeze test");
    let dark_region = border_with(&block);
    set_requested_theme(&dark_region, DARK);
    window.load(&dark_region);
    let color = foreground(&block).expect("TextBlock should have a SolidColorBrush foreground");
    assert!(color.r > 128, "Dark theme foreground should be light. Got R={}", color.r);
}

/// Uno `When_Theme_Changes_TextBlock_Foreground_Updates`: the default foreground follows a parent
/// RequestedTheme change.
#[test]
fn when_theme_changes_text_block_foreground_updates() {
    let window = Window::new();
    let root = sized(uno_element::StackPanel::create(), 200.0, 200.0);
    let block = text_block("Hello");
    add_child(&root, &block);
    window.load(&root);
    let default_fg = foreground(&block);
    set_requested_theme(&root, DARK);
    window.idle();
    let dark_fg = foreground(&block);
    assert!(default_fg.is_some(), "Should have foreground in Default theme");
    assert!(dark_fg.is_some(), "Should have foreground in Dark theme");
    assert_ne!(default_fg, dark_fg, "TextBlock foreground should change");
}

/// Uno `When_Root_Theme_Cycles_Dark_Default_TextBlock_Foreground_Restores`: Light -> Dark ->
/// Default restores the Light (dark) default foreground on an existing TextBlock.
#[test]
fn when_root_theme_cycles_dark_default_text_block_foreground_restores() {
    let window = Window::new();
    let block = text_block("Test");
    let root = border_with(&block);
    window.load(&root);
    let light = foreground(&block).expect("TextBlock should have SolidColorBrush foreground");
    assert!(light.r < 128, "Light theme foreground should be dark, got {light:?}");
    set_requested_theme(&root, DARK);
    window.idle();
    let dark = foreground(&block).expect("TextBlock should have foreground in Dark theme");
    assert!(dark.r > 128, "Dark theme foreground should be light, got {dark:?}");
    set_requested_theme(&root, DEFAULT);
    window.idle();
    let restored = foreground(&block).expect("TextBlock should have foreground after theme restore");
    assert!(restored.r < 128, "After Dark->Default cycle, foreground should be dark, got {restored:?}");
}

/// Uno `When_Root_Theme_Cycles_New_Content_Has_Correct_Foreground`: a TextBlock added after a
/// Dark -> Default cycle has the Light (dark) foreground.
#[test]
fn when_root_theme_cycles_new_content_has_correct_foreground() {
    let window = Window::new();
    let root = sized(uno_element::StackPanel::create(), 200.0, 200.0);
    window.load(&root);
    set_requested_theme(&root, DARK);
    window.idle();
    set_requested_theme(&root, DEFAULT);
    window.idle();
    let block = text_block("New content");
    add_child(&root, &block);
    window.idle();
    let color = foreground(&block).expect("New TextBlock should have foreground");
    assert!(color.r < 128, "New TextBlock after Dark->Default cycle should have dark foreground, got {color:?}");
}

/// `BasicThemeResources_Test.xaml` (uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/
/// Controls), without `x:Class` and the designer namespaces.
const BASIC_THEME_RESOURCES: &str = r#"<UserControl
	xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
	xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
	Background="{ThemeResource ApplicationPageBackgroundThemeBrush}">
	<UserControl.Resources>
		<ResourceDictionary>
			<ResourceDictionary.ThemeDictionaries>
				<ResourceDictionary x:Key="HighContrast"><SolidColorBrush x:Key="LocalThemeColor" Color="Red" /></ResourceDictionary>
				<ResourceDictionary x:Key="Default"><SolidColorBrush x:Key="LocalThemeColor" Color="Gray" /></ResourceDictionary>
				<ResourceDictionary x:Key="Dark"><SolidColorBrush x:Key="LocalThemeColor" Color="Blue" /></ResourceDictionary>
				<ResourceDictionary x:Key="Light"><SolidColorBrush x:Key="LocalThemeColor" Color="Yellow" /></ResourceDictionary>
			</ResourceDictionary.ThemeDictionaries>
			<SolidColorBrush x:Key="LocalThemeColor2" Color="Green" />
		</ResourceDictionary>
	</UserControl.Resources>
	<StackPanel Spacing="10" Background="{ThemeResource ApplicationPageBackgroundThemeBrush}">
		<Grid>
			<Grid.ColumnDefinitions><ColumnDefinition /><ColumnDefinition /><ColumnDefinition /></Grid.ColumnDefinitions>
			COLUMNS
		</Grid>
	</StackPanel>
</UserControl>"#;

fn basic_theme_resources_column(col: usize, theme: &str) -> String {
    let border = |row: usize, name: &str, ext: &str, key: &str| {
        format!(
            r#"<Border x:Name="col{col}_{name}" Width="300" Height="50" Background="{{{ext} {key}}}"><TextBlock x:Name="col{col}_text{row}">text {row}</TextBlock></Border>"#
        )
    };
    format!(
        r#"<StackPanel x:Name="col{col}Panel" Spacing="10" RequestedTheme="{theme}" Grid.Column="{col}">{}{}{}{}</StackPanel>"#,
        border(0, "ThemeResource_Themed", "ThemeResource", "LocalThemeColor"),
        border(1, "StaticResource_Themed", "StaticResource", "LocalThemeColor"),
        border(2, "ThemeResource_Static", "ThemeResource", "LocalThemeColor2"),
        border(3, "StaticResource_Static", "StaticResource", "LocalThemeColor2"),
    )
}

/// Uno `When_ParentThemeChanges_BasicThemeResources_FullRepro`: three columns (Default, Dark,
/// Light) of ThemeResource/StaticResource backgrounds and default-foreground TextBlocks follow
/// the page's RequestedTheme Light -> Dark -> Default, and explicit columns keep their theme.
#[test]
fn when_parent_theme_changes_basic_theme_resources_full_repro() {
    use uno_meta::tables::PROP_BORDER_BACKGROUND;
    use uno_types::Color;
    let window = Window::new();
    let columns: String = [(0, "Default"), (1, "Dark"), (2, "Light")]
        .iter()
        .map(|(col, theme)| basic_theme_resources_column(*col, theme))
        .collect();
    let page = uno_xaml::XamlReader::load(&BASIC_THEME_RESOURCES.replace("COLUMNS", &columns), None).expect("page loads");
    window.load(&page);

    let find = |name: &str| uno_props::namescope::find_name(&page, name).unwrap_or_else(|| panic!("{name}"));
    let bg = |name: &str| match find(name).get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) {
        Value::Object(brush) => uno_props::SolidColorBrush::color(&brush).expect("solid"),
        other => panic!("{name} background {other:?}"),
    };
    let texts = |col: usize| (0..4).map(|row| find(&format!("col{col}_text{row}"))).collect::<Vec<_>>();
    let yellow = Color { a: 255, r: 255, g: 255, b: 0 };
    let blue = Color { a: 255, r: 0, g: 0, b: 255 };
    let green = Color { a: 255, r: 0, g: 128, b: 0 };

    // Initial state: the app is Light, the page sets no RequestedTheme.
    assert_eq!(bg("col0_ThemeResource_Themed"), yellow, "Init col0 row0");
    assert_eq!(bg("col0_ThemeResource_Static"), green, "Init col0 row2");
    assert_eq!(bg("col0_StaticResource_Static"), green, "Init col0 row3");
    assert_eq!(bg("col1_ThemeResource_Themed"), blue, "Init col1 row0");
    assert_eq!(bg("col1_ThemeResource_Static"), green, "Init col1 row2");
    assert_eq!(bg("col1_StaticResource_Static"), green, "Init col1 row3");
    assert_eq!(bg("col2_ThemeResource_Themed"), yellow, "Init col2 row0");
    assert_eq!(bg("col2_ThemeResource_Static"), green, "Init col2 row2");
    assert_eq!(bg("col2_StaticResource_Static"), green, "Init col2 row3");
    let light_fg = foreground(&texts(0)[0]).expect("col0 text foreground");
    let dark_fg = foreground(&texts(1)[0]).expect("col1 text foreground");
    assert_ne!(light_fg, dark_fg, "Light and Dark foregrounds must differ");
    let check = |col: usize, expected: Color, phase: &str| {
        for (row, block) in texts(col).iter().enumerate() {
            assert_eq!(foreground(block), Some(expected), "{phase}: col{col}_text{row}");
        }
    };
    check(0, light_fg, "Init");
    check(1, dark_fg, "Init");
    check(2, light_fg, "Init");

    set_requested_theme(&page, DARK);
    window.idle();
    assert_eq!(bg("col0_ThemeResource_Themed"), blue, "Dark: col0 row0 switches to Blue");
    assert_eq!(bg("col1_ThemeResource_Themed"), blue, "Dark: col1 row0 stays Blue");
    assert_eq!(bg("col2_ThemeResource_Themed"), yellow, "Dark: col2 row0 stays Yellow");
    check(0, dark_fg, "Dark");
    check(1, dark_fg, "Dark");
    check(2, light_fg, "Dark");
    assert_eq!(uno_props::effective_theme(&find("col0Panel")), uno_props::Theme::Dark);
    assert_eq!(uno_props::effective_theme(&find("col1Panel")), uno_props::Theme::Dark);
    assert_eq!(uno_props::effective_theme(&find("col2Panel")), uno_props::Theme::Light);

    set_requested_theme(&page, DEFAULT);
    window.idle();
    assert_eq!(bg("col0_ThemeResource_Themed"), yellow, "Default: col0 row0 reverts to Yellow");
    assert_eq!(bg("col1_ThemeResource_Themed"), blue, "Default: col1 row0 stays Blue");
    assert_eq!(bg("col2_ThemeResource_Themed"), yellow, "Default: col2 row0 stays Yellow");
    check(0, light_fg, "Default");
    check(1, dark_fg, "Default");
    check(2, light_fg, "Default");
}

// ---- Default-foreground heading pixels (08-53, R1) ----------------------------------------------

/// Renders a bare 20px "Heading" TextBlock (no Foreground anywhere) at the window origin in a
/// headless window whose system base theme is `theme`, the way the catalog renders a page, and
/// returns the most opaque ink pixel inside the block as RGBA.
fn heading_ink(theme: uno_props::Theme) -> [u8; 4] {
    use uno_styling::framework_theming::{FixedSystemSettings, clear_system_settings};
    let mut host = uno_host_headless::HeadlessHost::new(300.0, 100.0, 1.0).expect("headless host");
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    uno_host_headless::apply_system_settings(
        std::sync::Arc::new(FixedSystemSettings { base_theme: theme, ..FixedSystemSettings::light() }),
        1.0,
    );
    let panel = uno_element::StackPanel::create();
    let heading = text_block("Heading");
    heading.set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(20.0)).expect("FontSize");
    add_child(&panel, &heading);
    host.set_content(panel).expect("content");
    host.run_until_idle().expect("settles");
    let pixels = host.pixels();
    clear_system_settings();
    let size = UIElement::render_size(&heading);
    let mut ink = [0u8; 4];
    for y in 0..(size.height.ceil() as usize).min(100) {
        for x in 0..(size.width.ceil() as usize).min(300) {
            let i = (y * 300 + x) * 4;
            if pixels[i + 3] > ink[3] {
                ink = pixels[i..i + 4].try_into().expect("pixel");
            }
        }
    }
    ink
}

/// WinUI/Uno draw a TextBlock with no Foreground with `DefaultTextForegroundThemeBrush`
/// (`TextFillColorPrimary`, `GetDefaultTextBrush` at the root of the `TextFormatting` chain): a
/// solid glyph stem is #E4000000 in Light and #FFFFFFFF in Dark, not opaque black.
#[test]
fn heading_without_foreground_draws_text_fill_color_primary() {
    let light = heading_ink(uno_props::Theme::Light);
    assert!(
        light[..3].iter().all(|&c| c <= 2) && light[3].abs_diff(0xE4) <= 2,
        "Light heading ink is TextFillColorPrimary #E4000000: {light:?}"
    );
    let dark = heading_ink(uno_props::Theme::Dark);
    assert!(
        dark.iter().all(|&c| c >= 0xFD),
        "Dark heading ink is TextFillColorPrimary #FFFFFFFF: {dark:?}"
    );
}

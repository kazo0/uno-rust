//! Fluent CommandBar, InfoBar and SplitView pixels (G2, CTRL-02): the catalog's CommandsLayout
//! page draws its AppBarButton icons and labels, its InfoBar titles and messages, and its
//! SplitView pane background under the real Fluent templates.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBarButton_Partial.cpp
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBarPanel.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SplitView_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AppBarButton.cs

mod support;

use uno_base::Strong;
use uno_element::{Control, FrameworkElement, UIElement, VisualTreeHelper};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_SYMBOLICON;
use uno_props::DependencyObject;

const SIZE: (f32, f32) = (800.0, 600.0);

const COMMAND_BAR: &str = r#"
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Margin="24" Width="560" HorizontalAlignment="Left">
    <CommandBar x:Name="Bar" IsOpen="False" DefaultLabelPosition="Right">
        <CommandBar.PrimaryCommands>
            <AppBarButton x:Name="AddButton" Label="Add" Icon="Add" />
            <AppBarSeparator />
            <AppBarToggleButton x:Name="FavoriteToggle" Label="Favorite" IsChecked="True" Icon="Favorite" />
        </CommandBar.PrimaryCommands>
    </CommandBar>
</StackPanel>"#;

/// The window pixels of `element`'s arranged box, as RGBA quads.
fn crop(host: &HeadlessHost, element: &Strong<DependencyObject>) -> Vec<[u8; 4]> {
    let frame = host.pixels();
    let m = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    let (x0, y0) = (m.offset_x.round() as usize, m.offset_y.round() as usize);
    let (w, h) = (size.width.round() as usize, size.height.round() as usize);
    let mut out = Vec::new();
    for y in y0..(y0 + h).min(SIZE.1 as usize) {
        for x in x0..(x0 + w).min(SIZE.0 as usize) {
            let i = (y * SIZE.0 as usize + x) * 4;
            out.push(frame[i..i + 4].try_into().expect("pixel"));
        }
    }
    out
}

/// The element draws: its box holds more than one colour.
fn draws(host: &HeadlessHost, element: &Strong<DependencyObject>) -> bool {
    let mut colors = crop(host, element);
    colors.sort_unstable();
    colors.dedup();
    colors.len() > 1
}

fn part(control: &Strong<DependencyObject>, name: &str) -> Strong<DependencyObject> {
    Control::get_template_child(control, name).unwrap_or_else(|| panic!("template part {name}"))
}

fn find_descendant(root: &Strong<DependencyObject>, ty: u32) -> Option<Strong<DependencyObject>> {
    if root.type_index() == TypeIndex(ty) {
        return Some(root.clone());
    }
    (0..VisualTreeHelper::get_children_count(root))
        .filter_map(|i| VisualTreeHelper::get_child(root, i as i32))
        .find_map(|child| find_descendant(&child, ty))
}

#[test]
fn command_bar_more_button_is_48_wide() {
    let page = include_str!("../../../apps/catalog/pages/CommandsLayout.xaml");
    let (_host, root) = support::load_page(page, SIZE);
    let bar = FrameworkElement::find_name(&root, "SampleCommandBar").expect("SampleCommandBar");
    assert_eq!(UIElement::render_size(&part(&bar, "MoreButton")).width, 48.0);
}

#[test]
fn command_bar_minimal_height_is_24() {
    let page = COMMAND_BAR.replace("IsOpen=\"False\"", "IsOpen=\"False\" ClosedDisplayMode=\"Minimal\"");
    let (_host, root) = support::load_page(&page, SIZE);
    let bar = FrameworkElement::find_name(&root, "Bar").expect("Bar");
    assert_eq!(UIElement::render_size(&bar).height, 24.0);
}

/// With `DefaultLabelPosition="Right"` the Fluent `LabelOnRight` state moves `TextLabel` to
/// `(Grid.Row)=0`, `(Grid.Column)=1` (attached-property storyboard targets with string key-frame
/// values), the width storyboard frees the style's fixed 68 px width, the compact bar is 48 px
/// and its `LayoutRoot.Clip` (bound to `TemplateSettings.ClipRect`) shows the commands: icon and
/// label both draw, the label to the right of the icon.
#[test]
fn app_bar_button_draws_icon_and_label() {
    let (host, root) = support::load_page(COMMAND_BAR, SIZE);
    let bar = FrameworkElement::find_name(&root, "Bar").expect("Bar");
    assert_eq!(UIElement::render_size(&bar).height, 48.0, "the compact bar is AppBarThemeCompactHeight tall");
    for name in ["AddButton", "FavoriteToggle"] {
        let button = FrameworkElement::find_name(&root, name).expect(name);
        let label = part(&button, "TextLabel");
        let icon = find_descendant(&part(&button, "ContentViewbox"), TYPE_SYMBOLICON).expect("SymbolIcon");
        assert!(draws(&host, &label), "{name}: the label draws");
        assert!(draws(&host, &icon), "{name}: the icon draws");
        let label_x = UIElement::transform_to_visual(&label, None).offset_x;
        let icon_x = UIElement::transform_to_visual(&icon, None).offset_x;
        assert!(label_x > icon_x, "{name}: the label sits right of the icon ({label_x} > {icon_x})");
        assert!(UIElement::render_size(&button).height <= 48.0, "{name}: LabelOnRight is compact height");
    }
    let favorite = FrameworkElement::find_name(&root, "FavoriteToggle").expect("FavoriteToggle");
    assert!(UIElement::render_size(&favorite).width > 68.0, "the width storyboard lets Favorite size to its label");
}

/// Direct children of a CommandBar are its PrimaryCommands (`[ContentProperty("PrimaryCommands")]`,
/// XamlOM Modules/Controls/CommandBar.cs:157), beside `<CommandBar.Content>`.
#[test]
fn direct_children_of_a_command_bar_are_drawn_beside_its_content() {
    use uno_element::commands::CommandBar;
    use uno_element::{ContentControl, DependencyObjectCollection};
    let xaml = r#"
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Margin="24" Width="560" HorizontalAlignment="Left">
    <CommandBar x:Name="Bar" DefaultLabelPosition="Right">
        <CommandBar.Content><TextBlock x:Name="Title" Text="Title" /></CommandBar.Content>
        <AppBarButton x:Name="AddButton" Label="Add" Icon="Add" />
        <AppBarSeparator x:Name="Separator" />
        <AppBarToggleButton x:Name="FavoriteToggle" Label="Favorite" Icon="Favorite" />
    </CommandBar>
</StackPanel>"#;
    let (host, root) = support::load_page(xaml, SIZE);
    let named = |name| FrameworkElement::find_name(&root, name).expect(name);
    let (bar, title) = (named("Bar"), named("Title"));
    assert_eq!(ContentControl::content(&bar), uno_props::Value::Object(title.clone()));
    let commands = ["AddButton", "Separator", "FavoriteToggle"].map(named);
    let primary = CommandBar::primary_commands(&bar);
    let items = (0..DependencyObjectCollection::size(&primary)).map(|i| DependencyObjectCollection::get_at(&primary, i));
    assert!(items.eq(commands.iter().map(|command| Ok(uno_props::Value::Object(command.clone())))));

    let box_of = |element: &Strong<DependencyObject>| {
        let (at, size) = (UIElement::transform_to_visual(element, None), UIElement::render_size(element));
        (at.offset_x, at.offset_y, at.offset_x + f64::from(size.width), at.offset_y + f64::from(size.height))
    };
    assert!(draws(&host, &title), "the content draws");
    let outer = box_of(&bar);
    let mut left = box_of(&title).2;
    for command in &commands {
        let at = box_of(command);
        assert!(at.0 >= left && at.2 > at.0 && at.2 <= outer.2, "{at:?} after {left} in {outer:?}");
        assert!(at.1 >= outer.1 && at.3 > at.1 && at.3 <= outer.3, "{at:?} in {outer:?}");
        assert!(draws(&host, command), "the command at {at:?} draws");
        left = at.2;
    }
}

fn current_state(control: &DependencyObject, group_name: &str) -> Option<String> {
    use uno_element::{VisualState, VisualStateGroup, VisualStateManager};
    let root = Control::template_root(control)?;
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))
        .and_then(|group| VisualStateGroup::current_state(&group))
        .and_then(|state| VisualState::name(&state))
}

/// The CommandsLayout page's `IsExpanded="True"` Expander (Expander.cpp OnApplyTemplate runs
/// `UpdateExpandState(false)`): after load the expander is in `ExpandDown`/`Down`, the header
/// ToggleButton (two-way bound to `IsExpanded`) is checked and in its `Checked` common state,
/// whose setter requests the up chevron via `NormalOn`. Static v1 draws the template's
/// fallback glyph independently of that state.
#[test]
fn expanded_expander_shows_up_chevron() {
    use uno_element::buttons::ToggleButton;
    use uno_element::{AnimatedIcon, IconElement};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{PROP_FONTICON_GLYPH, TYPE_FONTICON};
    use uno_props::Value;
    let xaml = r#"
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Margin="24" Width="560" HorizontalAlignment="Left">
    <Expander x:Name="ExpanderExpanded" Header="Expanded" IsExpanded="True" Content="The expanded content." />
    <Expander x:Name="ExpanderCollapsed" Header="Collapsed" Content="Hidden content." />
</StackPanel>"#;
    let (host, root) = support::load_page(xaml, SIZE);
    let expanded = FrameworkElement::find_name(&root, "ExpanderExpanded").expect("ExpanderExpanded");
    assert_eq!(current_state(&expanded, "ExpandStates").as_deref(), Some("ExpandDown"));
    assert_eq!(current_state(&expanded, "ExpandDirectionStates").as_deref(), Some("Down"));
    let header = part(&expanded, "ExpanderHeader");
    assert_eq!(ToggleButton::is_checked(&header), Some(true), "the header toggle follows IsExpanded");
    assert_eq!(current_state(&header, "CommonStates").as_deref(), Some("Checked"));
    let chevron = part(&header, "ExpandCollapseChevron");
    assert_eq!(AnimatedIcon::get_state(&chevron), "NormalOn", "the chevron is in its expanded (On) state");

    let content = part(&expanded, "ExpanderContent");
    let size = UIElement::render_size(&content);
    assert!(size.height > 0.0, "the expanded content is laid out ({size:?})");
    assert!(draws(&host, &content), "the expanded content draws");

    let collapsed = FrameworkElement::find_name(&root, "ExpanderCollapsed").expect("ExpanderCollapsed");
    assert_eq!(current_state(&collapsed, "ExpandStates").as_deref(), Some("CollapseUp"));
    let collapsed_header = part(&collapsed, "ExpanderHeader");
    assert_eq!(ToggleButton::is_checked(&collapsed_header), Some(false));
    let collapsed_chevron = part(&collapsed_header, "ExpandCollapseChevron");
    assert_eq!(AnimatedIcon::get_state(&collapsed_chevron), "NormalOff");

    // ExpanderHeaderDownStyle uses ExpanderChevronDownGlyph for both states when
    // AnimatedChevronUpDownSmallVisualSource is unavailable. Check the live child and ink.
    for icon in [&chevron, &collapsed_chevron] {
        let fallback = IconElement::child(icon).expect("chevron fallback");
        assert_eq!(fallback.type_index(), TypeIndex(TYPE_FONTICON));
        assert_eq!(fallback.get_value(PropertyIndex(PROP_FONTICON_GLYPH)), Value::Str("\u{E70D}".into()));
        assert!(draws(&host, icon), "the fallback chevron draws");
    }
    assert_eq!(crop(&host, &chevron), crop(&host, &collapsed_chevron), "same static fallback");
}

/// InfoBarPanel enumerates its `Children` for the live tree and the renderer (Panel's child
/// walk), so the Title and Message text blocks it arranges draw.
#[test]
fn info_bar_draws_title_and_message() {
    let xaml = r#"
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Margin="24" Width="560" HorizontalAlignment="Left">
    <InfoBar x:Name="Info" IsOpen="True" Severity="Error" Title="Error" Message="Something went wrong." />
</StackPanel>"#;
    let (host, root) = support::load_page(xaml, SIZE);
    let info = FrameworkElement::find_name(&root, "Info").expect("Info");
    for name in ["Title", "Message"] {
        let text = part(&info, name);
        assert!(UIElement::render_size(&text).width > 0.0, "{name} is arranged");
        assert!(draws(&host, &text), "{name} draws");
    }
}

/// The open inline pane draws `SplitViewPaneBackground` behind the pane content, distinct from
/// the (transparent) content area.
#[test]
fn split_view_draws_pane_background() {
    let xaml = r#"
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Margin="24" Width="560" HorizontalAlignment="Left">
    <SplitView x:Name="Split" IsPaneOpen="True" DisplayMode="Inline" OpenPaneLength="160" Height="120">
        <SplitView.Pane><TextBlock Text="Pane" Margin="12" /></SplitView.Pane>
        <SplitView.Content><TextBlock Text="Content" Margin="12" /></SplitView.Content>
    </SplitView>
</StackPanel>"#;
    let (host, root) = support::load_page(xaml, SIZE);
    let split = FrameworkElement::find_name(&root, "Split").expect("Split");
    let pane = part(&split, "PaneRoot");
    let pixels = crop(&host, &pane);
    let corner = pixels[pixels.len() - 4];
    assert_eq!(corner[3], 255, "the pane background is opaque: {corner:?}");
    let content = part(&split, "ContentRoot");
    let content_corner = *crop(&host, &content).last().expect("content pixels");
    assert_ne!(corner, content_corner, "the pane background differs from the content area");
}

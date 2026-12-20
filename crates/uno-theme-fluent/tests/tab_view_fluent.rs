//! Fluent template corners through `primitives:CornerRadiusFilterConverter` (CTRL-02, CTRL-03):
//! the selected TabViewItem's `TabContainer` gets its top-only radius and the NavigationView
//! `RootSplitView` gets its right-only radius.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Common/CornerRadiusFilterConverter.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/CommonStyles/CommonStylesTests.mux.cs

mod support;

use uno_base::Strong;
use uno_element::Control;
use uno_element::tabs::TabView;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_CONTROL_CORNERRADIUS, PROP_GRID_CORNERRADIUS};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::CornerRadius;

fn corner_radius(element: &Strong<DependencyObject>, property: u32) -> CornerRadius {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::CornerRadius(radius)) => radius,
        other => panic!("{:?}: {other:?}", element.type_index()),
    }
}

/// The selected Fluent TabViewItem's `TabContainer` binds the item's `CornerRadius`
/// (`OverlayCornerRadius` 8,8,8,8) through `TopCornerRadiusFilterConverter`: 8,8,0,0.
#[test]
fn selected_tab_container_has_rounded_top_corners() {
    let (_host, root) = support::load_page(
        r#"<TabView xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" SelectedIndex="0" Height="200">
    <TabViewItem Header="Document 1"><TextBlock Text="The first document." Margin="12" /></TabViewItem>
    <TabViewItem Header="Document 2"><TextBlock Text="The second document." Margin="12" /></TabViewItem>
</TabView>"#,
        (400.0, 300.0),
    );

    let selected = TabView::container_from_index(&root, TabView::selected_index(&root))
        .expect("selected TabViewItem");
    let tab_container = Control::get_template_child(&selected, "TabContainer").expect("TabContainer");
    assert_eq!(
        corner_radius(&tab_container, PROP_GRID_CORNERRADIUS),
        CornerRadius { top_left: 8.0, top_right: 8.0, bottom_right: 0.0, bottom_left: 0.0 }
    );
}

/// The left-compact Fluent NavigationView's `RootSplitView` binds `OverlayCornerRadius` through
/// `RightCornerRadiusFilterConverter` (0,8,8,0); its `ContentGrid` keeps the static
/// `NavigationViewContentGridCornerRadius` (8,0,0,0).
#[test]
fn navigation_view_content_grid_has_right_corners() {
    let (_host, root) = support::load_page(
        r#"<NavigationView xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" PaneDisplayMode="LeftCompact" IsSettingsVisible="False" IsBackButtonVisible="Collapsed" Height="200" VerticalAlignment="Top">
    <NavigationView.MenuItems>
        <NavigationViewItem Content="Home" IsSelected="True" Icon="Home" />
        <NavigationViewItem Content="Mail" Icon="Mail" />
    </NavigationView.MenuItems>
    <TextBlock Text="Compact pane content" Margin="12" />
</NavigationView>"#,
        (400.0, 300.0),
    );

    let root_split_view = Control::get_template_child(&root, "RootSplitView").expect("RootSplitView");
    assert_eq!(
        corner_radius(&root_split_view, PROP_CONTROL_CORNERRADIUS),
        CornerRadius { top_left: 0.0, top_right: 8.0, bottom_right: 8.0, bottom_left: 0.0 }
    );
    let content_grid = Control::get_template_child(&root, "ContentGrid").expect("ContentGrid");
    assert_eq!(
        corner_radius(&content_grid, PROP_GRID_CORNERRADIUS),
        CornerRadius { top_left: 8.0, top_right: 0.0, bottom_right: 0.0, bottom_left: 0.0 }
    );
}

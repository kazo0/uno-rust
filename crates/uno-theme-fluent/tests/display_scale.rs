//! A page whose display scale changes is the page that was made at the new scale (HOST-03, D-04):
//! the same sizes, positions and pixels, under the Fluent theme and with an open flyout.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp (the new layout after "zoom scaled is changed")
//!
//! Here and not with the other tests of the scale, because only this crate has the theme, the XAML
//! loader and the headless host.

mod support;

use uno_base::Strong;
use uno_element::{FlyoutBase, FrameworkElement, UIElement, VisualTreeHelper};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, type_info};
use uno_meta::tables::PROP_BUTTON_FLYOUT;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;

const SIZE: SizeF = SizeF { width: 480.0, height: 360.0 };

/// Sizes that no scale makes whole, a third for each column, and the controls of a usual page.
///
/// The TextBox and the presenter of the flyout have no border line here: `Border` rounds its
/// thickness when the property is set, at the scale of that time, as Uno does
/// (tracking/deviations/15-05-border-keeps-its-thickness.md). All others are compared.
const PAGE: &str = r##"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
<Grid Background="#FFFFFFFF">
  <Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition/><ColumnDefinition/></Grid.ColumnDefinitions>
  <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition/><RowDefinition/></Grid.RowDefinitions>
  <Border Background="#FF2E7D32" Width="33.3" Height="17.7" Padding="3.3">
    <Border Background="#FFFFC107" Margin="1.7"/>
  </Border>
  <Border Grid.Column="1" Background="#FF1565C0" Margin="6.1" Padding="2.3">
    <Grid Background="#FFE0E0E0" Width="33.3">
      <Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition/><ColumnDefinition/></Grid.ColumnDefinitions>
      <Border Background="#FFD32F2F" Height="33.3"/>
      <Border Grid.Column="2" Background="#FF7B1FA2"/>
    </Grid>
  </Border>
  <TextBlock Grid.Column="2" TextWrapping="Wrap" Margin="3.3">A text that is long enough to wrap in its column</TextBlock>
  <StackPanel Grid.Row="1" Spacing="3.7">
    <TextBlock IsTextScaleFactorEnabled="False" FontSize="13.3">A fixed text</TextBlock>
    <TextBox Text="Written" Width="111.1" BorderThickness="0"/>
    <Button x:Name="Opens" Content="Opens"><Button.Flyout><Flyout Placement="Bottom">
      <Flyout.FlyoutPresenterStyle><Style TargetType="FlyoutPresenter" BasedOn="{StaticResource DefaultFlyoutPresenterStyle}">
        <Setter Property="BorderThickness" Value="0"/>
      </Style></Flyout.FlyoutPresenterStyle>
      <StackPanel><TextBlock>In the flyout</TextBlock><Border Background="#FF00695C" Width="33.3" Height="7.7"/></StackPanel>
    </Flyout></Button.Flyout></Button>
  </StackPanel>
  <ListView Grid.Row="1" Grid.Column="1" Grid.RowSpan="2">
    <x:String>One</x:String><x:String>Two</x:String><x:String>Three</x:String>
  </ListView>
  <Rectangle Grid.Row="1" Grid.Column="2" Width="40" Height="20" Stroke="#FF000000" StrokeThickness="1"/>
  <Image Grid.Row="2" Grid.Column="2" Width="33.3" Source="ms-appx:///Assets/square100.png"/>
</Grid></Page>"##;

/// The page at `scale`, with its flyout open.
fn open(scale: f32) -> (HeadlessHost, Element) {
    let mut host = HeadlessHost::new(SIZE.width, SIZE.height, scale).expect("headless host");
    let page = support::load(PAGE);
    host.set_content(page.clone()).expect("content");
    host.run_until_idle().expect("the page settles");
    let button = FrameworkElement::find_name(&page, "Opens").expect("Opens");
    let Value::Object(flyout) = button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) else { panic!("no flyout") };
    FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
    host.run_until_idle().expect("the flyout settles");
    (host, page)
}

/// Each element of the page and of the open flyout: type, DesiredSize, offset, RenderSize, slot.
fn layout(host: &HeadlessHost, page: &Element) -> Vec<String> {
    let mut lines = Vec::new();
    let popups = VisualTreeHelper::get_open_popups(host.content_root());
    assert_eq!(popups.len(), 1, "the flyout is open");
    let child = uno_element::Popup::child(&popups[0]).expect("the presenter");
    let mut stack = vec![(child, 0), (page.clone(), 0)];
    while let Some((element, depth)) = stack.pop() {
        lines.push(format!(
            "{:depth$}{} {:?} {:?} {:?} {:?}",
            "",
            type_info(element.type_index()).expect("type").name(),
            UIElement::desired_size(&element),
            UIElement::layout_offset(&element),
            UIElement::render_size(&element),
            UIElement::layout_slot(&element),
        ));
        for index in (0..VisualTreeHelper::get_children_count(&element) as i32).rev() {
            stack.push((VisualTreeHelper::get_child(&element, index).expect("child"), depth + 1));
        }
    }
    lines
}

/// The pixels that are not the same, as the rectangle around them.
fn difference(left: &[u8], right: &[u8], width: usize) -> Option<String> {
    assert_eq!(left.len(), right.len(), "the size of the pictures");
    let points: Vec<_> = (0..left.len() / 4)
        .filter(|at| left[at * 4..at * 4 + 4] != right[at * 4..at * 4 + 4])
        .map(|at| (at % width, at / width))
        .collect();
    let (xs, ys) = (points.iter().map(|point| point.0), points.iter().map(|point| point.1));
    Some(format!(
        "{} pixels, x {} to {}, y {} to {}",
        points.len(),
        xs.clone().min()?,
        xs.max()?,
        ys.clone().min()?,
        ys.max()?
    ))
}

#[test]
fn a_changed_page_is_a_fresh_page() {
    let fresh = [1.25, 1.5].map(|scale| {
        let (mut host, page) = open(scale);
        let shot = (scale, layout(&host, &page), host.pixels());
        host.end();
        shot
    });
    let (mut host, page) = open(1.0);
    let start = (layout(&host, &page), host.pixels());
    let mut wrong = Vec::new();
    for (scale, lines, pixels) in &fresh {
        host.set_metrics(SIZE, *scale);
        host.run_until_idle().expect("idle");
        let changed = layout(&host, &page);
        assert_eq!(changed.len(), lines.len(), "the elements at {scale}");
        let differ: Vec<_> = changed.iter().zip(lines).filter(|(changed, fresh)| changed != fresh).collect();
        if let Some((changed, fresh)) = differ.first() {
            wrong.push(format!("{scale}: {} of {} elements, the first:\n  {changed}\n  {fresh}", differ.len(), lines.len()));
        }
        if let Some(difference) = difference(&host.pixels(), pixels, (SIZE.width * scale) as usize) {
            wrong.push(format!("{scale}: {difference}"));
        }
    }
    host.set_metrics(SIZE, 1.0);
    host.run_until_idle().expect("idle");
    if layout(&host, &page) != start.0 || host.pixels() != start.1 {
        wrong.push("back at 1: not the page of the start".to_owned());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

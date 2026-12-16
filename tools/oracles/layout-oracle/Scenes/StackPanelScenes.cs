using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// StackPanel layout scene (plan 03-09, LAYT-02): vertical and horizontal orientation with
/// Spacing 3.3, a stretch child, a child larger than the available width, a collapsed child and
/// a padded/bordered panel. The numbers come from winui@14364e6c StackPanel.cpp MeasureOverride
/// and ArrangeOverride.
/// </summary>
public sealed class StackPanelOrientationSpacingScene : ILayoutScene
{
	public string Name => "stackpanel-orientation-spacing";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/StackPanel.cpp:24-140";

	public Size WindowSize => new(200, 100);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };

		var vertical = new StackPanel
		{
			Name = "vertical",
			Orientation = Orientation.Vertical,
			Spacing = 3.3,
		};
		vertical.Children.Add(new Border { Name = "v_a", Width = 40, Height = 20 });
		vertical.Children.Add(new FixedElement { Name = "v_stretch", MeasuredSize = new Size(10, 10) });
		vertical.Children.Add(new Border
		{
			Name = "v_collapsed",
			Width = 30,
			Height = 12,
			Visibility = Visibility.Collapsed,
		});
		vertical.Children.Add(new Border { Name = "v_b", Width = 50, Height = 15 });
		root.Add(vertical, new Size(120, 100), new Rect(0, 0, 120, 100));

		var horizontal = new StackPanel
		{
			Name = "horizontal",
			Orientation = Orientation.Horizontal,
			Spacing = 3.3,
		};
		horizontal.Children.Add(new Border { Name = "h_a", Width = 40, Height = 20 });
		horizontal.Children.Add(new Border { Name = "h_large", Width = 220, Height = 25 });
		horizontal.Children.Add(new FixedElement { Name = "h_stretch", MeasuredSize = new Size(10, 10) });
		root.Add(horizontal, new Size(200, 100), new Rect(0, 0, 200, 100));

		var padded = new StackPanel
		{
			Name = "padded",
			Orientation = Orientation.Vertical,
			Spacing = 3.3,
			Padding = new Thickness(2.25),
			BorderThickness = new Thickness(1.5),
		};
		padded.Children.Add(new Border { Name = "p_a", Width = 20, Height = 10 });
		padded.Children.Add(new Border { Name = "p_b", Width = 30, Height = 15 });
		root.Add(padded, new Size(100, 60), new Rect(0, 0, 100, 60));

		return root;
	}
}

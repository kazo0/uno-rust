using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// Border layout scene (plan 03-09, LAYT-02): a fractional BorderThickness (1.5) and Padding (2.25)
/// around fixed children with alignment variants, an asymmetric thickness/padding case and an
/// empty Border. The numbers come from winui@14364e6c Border.cpp MeasureOverride/ArrangeOverride,
/// HelperGetInnerRect and HelperGetCombinedThickness.
/// </summary>
public sealed class BorderThicknessPaddingScene : ILayoutScene
{
	public string Name => "border-thickness-padding";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/Border.cpp:206-330";

	public Size WindowSize => new(200, 100);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };
		var full = new Rect(0, 0, 200, 100);
		var thickness = new Thickness(1.5);
		var padding = new Thickness(2.25);

		void AddBorder(string name, Thickness borderThickness, Thickness borderPadding, UIElement? child, Rect slot)
		{
			var border = new Border
			{
				Name = name,
				BorderThickness = borderThickness,
				Padding = borderPadding,
				Child = child,
			};
			root.Add(border, new Size(slot.Width, slot.Height), slot);
		}

		AddBorder(
			"thickness_padding",
			thickness,
			padding,
			new Border
			{
				Name = "center_child",
				Width = 40,
				Height = 20,
				HorizontalAlignment = HorizontalAlignment.Center,
				VerticalAlignment = VerticalAlignment.Center,
			},
			full);

		AddBorder(
			"left_top",
			thickness,
			padding,
			new Border
			{
				Name = "left_top_child",
				Width = 40,
				Height = 20,
				HorizontalAlignment = HorizontalAlignment.Left,
				VerticalAlignment = VerticalAlignment.Top,
			},
			full);

		AddBorder(
			"right_bottom",
			thickness,
			padding,
			new Border
			{
				Name = "right_bottom_child",
				Width = 40,
				Height = 20,
				HorizontalAlignment = HorizontalAlignment.Right,
				VerticalAlignment = VerticalAlignment.Bottom,
			},
			full);

		AddBorder(
			"asymmetric",
			new Thickness(1.5, 2.5, 3.5, 4.5),
			new Thickness(2.25, 1.25, 3.25, 0.75),
			new Border { Name = "asym_child", Width = 30, Height = 15 },
			new Rect(10, 20, 150, 80));

		AddBorder("empty", thickness, padding, null, new Rect(0, 0, 80, 40));

		return root;
	}
}

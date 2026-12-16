using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// VariableSizedWrapGrid layout scene (plan 03-17, LAYT-02, D-21): ItemWidth 40.5, ItemHeight 30,
/// MaximumRowsOrColumns 3, RowSpan/ColumnSpan 2 items, in both orientations with Center/Stretch
/// and Right/Bottom child alignments. The numbers come from winui@14364e6c
/// VariableSizedWrapGrid_Partial.cpp MeasureOverride/ArrangeOverride/CalculateOccupancyMap and
/// VariableSizedWrapGrid_OccupancyMap.cpp.
/// </summary>
public sealed class VswgSpansScene : ILayoutScene
{
	public string Name => "vswg-spans";

	public string Source => "winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.cpp:77-584, src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_OccupancyMap.cpp:182-573";

	public Size WindowSize => new(320, 180);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };

		var vertical = new VariableSizedWrapGrid
		{
			Name = "vswg_v",
			ItemWidth = 40.5,
			ItemHeight = 30,
			MaximumRowsOrColumns = 3,
			Orientation = Orientation.Vertical,
			HorizontalChildrenAlignment = HorizontalAlignment.Center,
			VerticalChildrenAlignment = VerticalAlignment.Stretch,
		};
		AddItems(vertical, "v_i");

		var horizontal = new VariableSizedWrapGrid
		{
			Name = "vswg_h",
			ItemWidth = 40.5,
			ItemHeight = 30,
			MaximumRowsOrColumns = 3,
			Orientation = Orientation.Horizontal,
			HorizontalChildrenAlignment = HorizontalAlignment.Right,
			VerticalChildrenAlignment = VerticalAlignment.Bottom,
		};
		AddItems(horizontal, "h_i");

		root.Add(vertical, new Size(160, 180), new Rect(0, 0, 160, 180));
		root.Add(horizontal, new Size(160, 180), new Rect(160, 0, 160, 180));
		return root;
	}

	private static void AddItems(VariableSizedWrapGrid panel, string prefix)
	{
		void Add(string name, int rowSpan, int columnSpan, double? width, double? height)
		{
			var child = new Border
			{
				Name = name,
				Width = width ?? double.NaN,
				Height = height ?? double.NaN,
			};
			VariableSizedWrapGrid.SetRowSpan(child, rowSpan);
			VariableSizedWrapGrid.SetColumnSpan(child, columnSpan);
			panel.Children.Add(child);
		}

		Add($"{prefix}0", 2, 1, 12.25, 9.25);
		Add($"{prefix}1", 1, 2, 15.75, 8.25);
		Add($"{prefix}2", 2, 2, null, null);
		Add($"{prefix}3", 1, 1, 10.25, 7.25);
		Add($"{prefix}4", 1, 1, null, null);
		Add($"{prefix}5", 1, 1, 14.75, 6.25);
		Add($"{prefix}6", 1, 1, null, null);
	}
}

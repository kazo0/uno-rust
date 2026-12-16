using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// Grid layout scene (plan 03-15, LAYT-02): a 3x3 Grid with 1*, 2* and Auto columns, 1*, 40.5px
/// and Auto rows, RowSpacing 2.5, ColumnSpacing 1.5 and children of fractional sizes. The
/// numbers come from winui@14364e6c Grid.cpp MeasureOverride/ArrangeOverride, ResolveStar,
/// DistributeStarSpace and SetFinalSize.
/// </summary>
public sealed class GridStarAutoPixelScene : ILayoutScene
{
	public string Name => "grid-star-auto-pixel";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/Grid.cpp:981-1450";

	public Size WindowSize => new(200, 160);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };
		var grid = new Grid
		{
			Name = "grid",
			RowSpacing = 2.5,
			ColumnSpacing = 1.5,
		};
		grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
		grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(40.5, GridUnitType.Pixel) });
		grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
		grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
		grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(2, GridUnitType.Star) });
		grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

		void AddCell(string name, int row, int column, double width, double height)
		{
			var child = new Border { Name = name, Width = width, Height = height };
			Grid.SetRow(child, row);
			Grid.SetColumn(child, column);
			grid.Children.Add(child);
		}

		AddCell("c00", 0, 0, 33.3, 21.7);
		AddCell("c01", 0, 1, 27.25, 18.5);
		AddCell("c02", 0, 2, 15.5, 9.25);
		AddCell("c10", 1, 0, 44.4, 25.25);
		AddCell("c11", 1, 1, 12.75, 30.25);
		AddCell("c21", 2, 1, 35.25, 14.75);
		AddCell("c22", 2, 2, 19.5, 11.5);

		root.Add(grid, new Size(200, 160), new Rect(0, 0, 200, 160));
		return root;
	}
}

/// <summary>
/// Grid layout scene (plan 03-15, LAYT-02): spans across star and auto definitions,
/// MinWidth/MaxWidth and MinHeight/MaxHeight on definitions, and star rows/columns under a
/// constrained height/width. The numbers come from winui@14364e6c Grid.cpp
/// EnsureMinSizeInDefinitionRange, ResolveStar, DistributeStarSpace and SetFinalSize.
/// </summary>
public sealed class GridSpanMinMaxScene : ILayoutScene
{
	public string Name => "grid-span-minmax";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/Grid.cpp:505-699,812-950,1348-1450";

	public Size WindowSize => new(200, 140);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };
		var grid = new Grid { Name = "grid" };
		grid.ColumnDefinitions.Add(new ColumnDefinition
		{
			Width = new GridLength(1, GridUnitType.Star),
			MinWidth = 30,
			MaxWidth = 80,
		});
		grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
		grid.ColumnDefinitions.Add(new ColumnDefinition
		{
			Width = new GridLength(1, GridUnitType.Star),
			MinWidth = 40,
		});
		grid.RowDefinitions.Add(new RowDefinition
		{
			Height = new GridLength(1, GridUnitType.Star),
			MinHeight = 25,
			MaxHeight = 60,
		});
		grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });

		var spanAuto = new Border { Name = "span_auto", Width = 90, Height = 30 };
		Grid.SetRow(spanAuto, 0);
		Grid.SetColumn(spanAuto, 0);
		Grid.SetColumnSpan(spanAuto, 2);
		grid.Children.Add(spanAuto);

		var autoChild = new Border { Name = "auto_child", Width = 36.5, Height = 17.25 };
		Grid.SetRow(autoChild, 1);
		Grid.SetColumn(autoChild, 1);
		grid.Children.Add(autoChild);

		var tall = new Border { Name = "tall", Width = 22.5, Height = 70 };
		Grid.SetRow(tall, 0);
		Grid.SetColumn(tall, 2);
		Grid.SetRowSpan(tall, 2);
		grid.Children.Add(tall);

		var small = new Border { Name = "small", Width = 11.25, Height = 9.5 };
		Grid.SetRow(small, 1);
		Grid.SetColumn(small, 0);
		grid.Children.Add(small);

		root.Add(grid, new Size(200, 140), new Rect(0, 0, 200, 140));
		return root;
	}
}

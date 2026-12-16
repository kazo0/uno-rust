using System.Reflection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// Viewbox stretch scene (plan 03-18, LAYT-02): every Stretch x StretchDirection over a fixed
/// 50x20 child in a 120x88 slot (larger in both axes) and a 24x8 slot (smaller in both axes).
/// Slot sizes and positions are multiples of 8 so every scale lands on whole device pixels and
/// the scene measures Viewbox's scaling rather than the framework's available-size rounding.
/// The numbers come from winui@14364e6c Viewbox.cpp MeasureOverride/ArrangeOverride and
/// ComputeScaleFactor, plus Uno Viewbox.cs's Center/Center default alignment (HAS_UNO).
/// </summary>
public sealed class ViewboxStretchScene : ILayoutScene
{
	public string Name => "viewbox-stretch";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/Viewbox.cpp:76-315; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Viewbox/Viewbox.cs:144-425";

	public Size WindowSize => new(560, 480);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };
		Stretch[] stretches = [Stretch.None, Stretch.Fill, Stretch.Uniform, Stretch.UniformToFill];
		StretchDirection[] directions = [StretchDirection.UpOnly, StretchDirection.DownOnly, StretchDirection.Both];

		for (var s = 0; s < stretches.Length; s++)
		{
			for (var d = 0; d < directions.Length; d++)
			{
				AddViewbox(root, $"vb_{s}_{d}_a", $"c_{s}_{d}_a", stretches[s], directions[d],
					new Size(120, 88), new Rect(d * 176, s * 112, 120, 88));
				AddViewbox(root, $"vb_{s}_{d}_b", $"c_{s}_{d}_b", stretches[s], directions[d],
					new Size(24, 8), new Rect(d * 176 + 128, s * 112 + 24, 24, 8));
			}
		}

		return root;
	}

	private static void AddViewbox(SlotPanel root, string name, string childName, Stretch stretch, StretchDirection direction, Size available, Rect slot)
	{
		var child = new Border
		{
			Name = childName,
			Width = 50,
			Height = 20,
		};
		var viewbox = new Viewbox
		{
			Name = name,
			Stretch = stretch,
			StretchDirection = direction,
			Child = child,
		};
		root.Add(viewbox, available, slot);
	}
}

/// <summary>
/// ContentPresenter / ItemsPresenter / ScrollContentPresenter layout scene (plan 03-18, LAYT-02):
/// a ContentPresenter with UIElement content, padding and Center/Bottom content alignment; a
/// ContentPresenter with string content "Hi" in Open Sans 14; an ItemsPresenter with padding and
/// a two-item StackPanel (no header/footer); a ScrollContentPresenter with a 300x300 child in a
/// 100x80 viewport, both axes scrollable, offsets 0. The numbers come from
/// winui@14364e6c ContentPresenter.cpp MeasureOverride/ArrangeOverride, ItemsPresenter.cpp and
/// ScrollContentPresenter_Partial.cpp MeasureOverride/ArrangeOverride, with Uno's managed
/// ContentPresenter/ItemsPresenter/ScrollContentPresenter layout as the reference.
/// </summary>
public sealed class PresentersContentScene : ILayoutScene
{
	public string Name => "presenters-content";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/ContentPresenter.cpp:831-925, src/dxaml/xcp/core/core/elements/ItemsPresenter.cpp:216-290, src/dxaml/xcp/dxaml/lib/ScrollContentPresenter_Partial.cpp:1610-2530; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentPresenter/ContentPresenter.cs:1105-1235, src/Uno.UI/UI/Xaml/Controls/ItemsControl/ItemsPresenter.cs:360-425, src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.cs:107-205";

	public Size WindowSize => new(420, 240);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };

		// ContentPresenter with UIElement content, padding and Center/Bottom content alignment.
		var cpElement = new ContentPresenter
		{
			Name = "cp_elem",
			Padding = new Thickness(4, 2, 4, 2),
			HorizontalContentAlignment = HorizontalAlignment.Center,
			VerticalContentAlignment = VerticalAlignment.Bottom,
			Content = new Border
			{
				Name = "cp_elem_child",
				Width = 60,
				Height = 24,
			},
		};
		root.Add(cpElement, new Size(120, 80), new Rect(0, 0, 120, 80));

		// ContentPresenter with string content shown through the generated TextBlock.
		var cpString = new ContentPresenter
		{
			Name = "cp_string",
			Padding = new Thickness(6, 4, 6, 4),
			FontFamily = new FontFamily("Open Sans"),
			FontSize = 14,
			Content = "Hi",
		};
		root.Add(cpString, new Size(120, 60), new Rect(140, 0, 120, 60));

		// ItemsPresenter with padding and a two-item StackPanel items panel. ItemsControl is the
		// owner that creates the header/footer hosts and sets the panel; the scene invokes the same
		// internal methods directly so the standalone presenter's layout numbers are recorded.
		var ip = new ItemsPresenter
		{
			Name = "ip",
			Padding = new Thickness(12, 8, 12, 8),
		};
		typeof(ItemsPresenter).GetMethod("CreateHeaderAndFooter", BindingFlags.Instance | BindingFlags.NonPublic)!.Invoke(ip, null);
		var panel = new StackPanel { Name = "ip_panel" };
		panel.Children.Add(new Border { Name = "ip_i0", Width = 40, Height = 20 });
		panel.Children.Add(new Border { Name = "ip_i1", Width = 30, Height = 15 });
		typeof(ItemsPresenter).GetMethod("SetItemsPanel", BindingFlags.Instance | BindingFlags.NonPublic)!.Invoke(ip, new object[] { panel });
		root.Add(ip, new Size(100, 120), new Rect(280, 0, 100, 120));

		// ScrollContentPresenter with a 300x300 child in a 100x80 viewport, both axes scrollable.
		// Uno's managed MeasureOverride reads its ScrollOwner (a ScrollViewer) for min/max/scrollbar
		// visibility and only measures a child with infinity when the axis' ScrollBarVisibility is
		// not Disabled; the scene enables both axes so it matches WinUI's Can[H|V]erticallyScroll
		// path. The port's standalone presenter has no ScrollViewer.
		var scp = new ScrollContentPresenter
		{
			Name = "scp",
			CanHorizontallyScroll = true,
			CanVerticallyScroll = true,
			ScrollOwner = new ScrollViewer
			{
				HorizontalScrollBarVisibility = ScrollBarVisibility.Visible,
				VerticalScrollBarVisibility = ScrollBarVisibility.Visible,
			},
			Content = new Border
			{
				Name = "scp_child",
				Width = 300,
				Height = 300,
			},
		};
		root.Add(scp, new Size(100, 80), new Rect(0, 140, 100, 80));

		return root;
	}
}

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

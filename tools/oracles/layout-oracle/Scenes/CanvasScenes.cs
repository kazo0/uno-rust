using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// Canvas layout scene (plan 03-09, LAYT-02): fractional Canvas.Left/Canvas.Top on a fixed child
/// and on a child with no explicit size, plus a nested Canvas whose desired size is 0x0. The
/// numbers come from winui@14364e6c canvas.cpp MeasureOverride and ArrangeOverride.
/// </summary>
public sealed class CanvasAttachedMeasureScene : ILayoutScene
{
	public string Name => "canvas-attached-measure";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/canvas.cpp:20-80";

	public Size WindowSize => new(200, 100);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };

		var canvas = new Canvas { Name = "canvas" };

		var fixedChild = new Border { Name = "left_top_child", Width = 40, Height = 20 };
		Canvas.SetLeft(fixedChild, 10.4);
		Canvas.SetTop(fixedChild, 3.6);
		canvas.Children.Add(fixedChild);

		var noSize = new FixedElement { Name = "no_size_child", MeasuredSize = new Size(17.3, 9.7) };
		Canvas.SetLeft(noSize, 25.6);
		Canvas.SetTop(noSize, 12.2);
		canvas.Children.Add(noSize);

		var inner = new Canvas { Name = "inner_canvas" };
		Canvas.SetLeft(inner, 5.3);
		Canvas.SetTop(inner, 7.7);
		var innerChild = new Border { Name = "inner_child", Width = 10, Height = 10 };
		Canvas.SetLeft(innerChild, 1.4);
		Canvas.SetTop(innerChild, 2.6);
		inner.Children.Add(innerChild);
		canvas.Children.Add(inner);

		root.Add(canvas, new Size(200, 100), new Rect(0, 0, 200, 100));

		return root;
	}
}

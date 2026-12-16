using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// RelativePanel layout scene (plan 03-17, LAYT-02): a constraint graph chaining LeftOf/RightOf/
/// Below/Align*With*/Align*WithPanel with fractional border, padding and margins. One constraint
/// uses a direct element reference; the rest name siblings. The numbers come from
/// winui@14364e6c RelativePanel.cpp MeasureOverride/ArrangeOverride and
/// components/relativepanel/lib/RPGraph.cpp MeasureNodes/CalculateDesiredSize/ArrangeNodes.
/// </summary>
public sealed class RelativePanelConstraintsScene : ILayoutScene
{
	public string Name => "relativepanel-constraints";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/RelativePanel.cpp:18-108, src/dxaml/xcp/components/relativepanel/lib/RPGraph.cpp:14-1226";

	public Size WindowSize => new(220, 160);

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };
		var panel = new RelativePanel
		{
			Name = "panel",
			BorderThickness = new Thickness(1.25),
			Padding = new Thickness(2.25),
		};

		Border Make(string name, double width, double height) => new()
		{
			Name = name,
			Width = width,
			Height = height,
		};

		var a = Make("a", 30.25, 18.25);
		a.Margin = new Thickness(1.25, 2.25, 0, 0);
		RelativePanel.SetAlignLeftWithPanel(a, true);
		RelativePanel.SetAlignTopWithPanel(a, true);
		panel.Children.Add(a);

		var b = Make("b", 24.75, 14.25);
		b.Margin = new Thickness(1.25, 0, 0, 0);
		RelativePanel.SetRightOf(b, a);
		RelativePanel.SetAlignTopWith(b, "a");
		panel.Children.Add(b);

		var c = Make("c", 20.25, 11.75);
		RelativePanel.SetBelow(c, "b");
		RelativePanel.SetAlignLeftWith(c, "b");
		panel.Children.Add(c);

		var d = Make("d", 28.25, 20.25);
		RelativePanel.SetAlignRightWithPanel(d, true);
		RelativePanel.SetAlignTopWithPanel(d, true);
		panel.Children.Add(d);

		var e = Make("e", 16.25, 9.75);
		RelativePanel.SetBelow(e, "d");
		RelativePanel.SetAlignRightWith(e, "d");
		panel.Children.Add(e);

		var f = Make("f", 40.25, 13.75);
		f.Margin = new Thickness(0, 1.25, 0, 0);
		RelativePanel.SetAlignHorizontalCenterWithPanel(f, true);
		RelativePanel.SetBelow(f, "c");
		panel.Children.Add(f);

		var g = Make("g", 22.25, 10.25);
		RelativePanel.SetAlignBottomWithPanel(g, true);
		RelativePanel.SetAlignHorizontalCenterWith(g, "f");
		panel.Children.Add(g);

		root.Add(panel, new Size(220, 160), new Rect(0, 0, 220, 160));
		return root;
	}
}

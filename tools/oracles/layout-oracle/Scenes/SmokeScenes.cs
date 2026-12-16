using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// Smoke scene (plan 03-02): a centred fixed-size Border with a fractional margin inside a Border
/// with a fractional border thickness. The values are chosen so layout rounding differs per scale,
/// visible in the child's layout slot (the root's rounded border thickness) and its aligned offset.
/// </summary>
public sealed class SmokeBorderMarginScene : ILayoutScene
{
	public string Name => "smoke-border-margin";

	public string Source => "phase3-smoke";

	public Size WindowSize => new(200, 100);

	public UIElement Build()
	{
		var child = new Border
		{
			Name = "child",
			Width = 50.5,
			Height = 20.25,
			Margin = new Thickness(3.3, 1.7, 0, 0),
			HorizontalAlignment = HorizontalAlignment.Center,
		};

		return new Border
		{
			Name = "root",
			BorderThickness = new Thickness(3.3, 1.7, 0, 0),
			Child = child,
		};
	}
}

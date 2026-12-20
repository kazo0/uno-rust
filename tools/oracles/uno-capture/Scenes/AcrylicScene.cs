using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The <c>acrylic-basic</c> golden scene (plan 08-25, CTRL-03): four coloured stripes behind two
/// Borders painted with AcrylicBrush at two tint settings — a light tint with the opacity-modifier
/// path (no TintLuminosityOpacity) and the Fluent dark in-app values (TintLuminosityOpacity set).
/// No AlwaysUseFallback Border: Uno at the pin ignores AlwaysUseFallback (its UpdateAcrylicBrush
/// always re-creates the acrylic) while WinUI and the port paint FallbackColor, so the two cannot
/// agree on that region (tracking/deviations/08-25-acrylic-in-scope.md).
/// </summary>
public sealed class AcrylicScene : ElementSceneBase
{
	public override string Name => "acrylic-basic";

	public override Size WindowSize => new(220, 120);

	private static Color Argb(uint argb) => Color.FromArgb(
		(byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);

	private static Border Box(string name, double left, double top, double width, double height, Brush background)
	{
		var border = new Border
		{
			Name = name,
			Width = width,
			Height = height,
			Background = background,
		};
		Canvas.SetLeft(border, left);
		Canvas.SetTop(border, top);
		return border;
	}

	protected override UIElement Build()
	{
		var canvas = new Canvas { Name = "root" };

		canvas.Children.Add(Box("stripe_red", 0, 0, 55, 120, new SolidColorBrush(Argb(0xFFE53935))));
		canvas.Children.Add(Box("stripe_green", 55, 0, 55, 120, new SolidColorBrush(Argb(0xFF43A047))));
		canvas.Children.Add(Box("stripe_blue", 110, 0, 55, 120, new SolidColorBrush(Argb(0xFF1E88E5))));
		canvas.Children.Add(Box("stripe_yellow", 165, 0, 55, 120, new SolidColorBrush(Argb(0xFFFFC107))));

		canvas.Children.Add(Box("acrylic_light", 10, 10, 95, 100, new AcrylicBrush
		{
			TintColor = Argb(0xFFFFFFFF),
			TintOpacity = 0.6,
			FallbackColor = Argb(0xFFF9F9F9),
		}));

		canvas.Children.Add(Box("acrylic_dark", 115, 10, 95, 100, new AcrylicBrush
		{
			TintColor = Argb(0xFF2C2C2C),
			TintOpacity = 0.15,
			TintLuminosityOpacity = 0.96,
			FallbackColor = Argb(0xFF2C2C2C),
		}));

		return new Border
		{
			Name = "root_border",
			Background = new SolidColorBrush(Argb(0xFFFFFFFF)),
			Child = canvas,
		};
	}
}

using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The <c>brushes-basic</c> golden scene (D-14, plan 03-20, LAYT-08): Borders painted with
/// LinearGradientBrush (relative mapping; absolute mapping with Reflect; Repeat), a
/// RadialGradientBrush with an off-centre GradientOrigin, a SolidColorBrush at Brush.Opacity 0.5,
/// a RelativeTransform-rotated gradient (square, so the relative-to-absolute conversion is the same
/// in WinUI and Uno), a gradient BorderBrush on a rounded Border, and a TextBlock whose Foreground
/// is a RadialGradientBrush (glyphs paint its FallbackColor, UnicodeText.BrushToColor).
/// </summary>
public sealed class BrushesScene : ElementSceneBase
{
	public override string Name => "brushes-basic";

	public override Size WindowSize => new(260, 180);

	private static Color Argb(uint argb) => Color.FromArgb(
		(byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);

	private static LinearGradientBrush Linear(Point start, Point end, uint from, uint to)
		=> new()
		{
			StartPoint = start,
			EndPoint = end,
			GradientStops =
			{
				new GradientStop { Offset = 0, Color = Argb(from) },
				new GradientStop { Offset = 1, Color = Argb(to) },
			},
		};

	private static Border Card(string name, double left, double top, double width, double height, Brush background)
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

		canvas.Children.Add(Card("linear_relative", 8, 8, 100, 30,
			Linear(new Point(0, 0), new Point(1, 0), 0xFFE53935, 0xFF1E88E5)));

		var reflect = Linear(new Point(10, 0), new Point(40, 0), 0xFF43A047, 0xFFFB8C00);
		reflect.MappingMode = BrushMappingMode.Absolute;
		reflect.SpreadMethod = GradientSpreadMethod.Reflect;
		canvas.Children.Add(Card("linear_absolute_reflect", 8, 44, 100, 30, reflect));

		var repeat = Linear(new Point(0, 0), new Point(0.2, 0), 0xFF8E24AA, 0xFFFFC107);
		repeat.SpreadMethod = GradientSpreadMethod.Repeat;
		canvas.Children.Add(Card("linear_repeat", 8, 80, 100, 30, repeat));

		var radial = new RadialGradientBrush { GradientOrigin = new Point(0.3, 0.3) };
		radial.GradientStops.Add(new GradientStop { Offset = 0, Color = Argb(0xFFFFFFFF) });
		radial.GradientStops.Add(new GradientStop { Offset = 1, Color = Argb(0xFF1E88E5) });
		canvas.Children.Add(Card("radial_origin", 120, 8, 70, 70, radial));

		canvas.Children.Add(Card("opacity", 120, 84, 70, 26,
			new SolidColorBrush(Argb(0xFF1E88E5)) { Opacity = 0.5 }));

		var rotated = Linear(new Point(0, 0), new Point(1, 0), 0xFFE53935, 0xFF1E88E5);
		rotated.RelativeTransform = new RotateTransform { Angle = 90, CenterX = 0.5, CenterY = 0.5 };
		canvas.Children.Add(Card("relative_transform", 200, 8, 50, 50, rotated));

		var ring = Card("gradient_border", 196, 66, 56, 44, new SolidColorBrush(Argb(0xFFF5F5F5)));
		ring.BorderThickness = new Thickness(4);
		ring.CornerRadius = new CornerRadius(8);
		ring.BorderBrush = Linear(new Point(0, 0), new Point(1, 1), 0xFF43A047, 0xFFFB8C00);
		canvas.Children.Add(ring);

		var foreground = new RadialGradientBrush { FallbackColor = Argb(0xFF6A1B9A) };
		foreground.GradientStops.Add(new GradientStop { Offset = 0, Color = Argb(0xFFE53935) });
		foreground.GradientStops.Add(new GradientStop { Offset = 1, Color = Argb(0xFF1E88E5) });
		var text = new TextBlock
		{
			Name = "gradient_text",
			Text = "Gradient text",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 20,
			Foreground = foreground,
		};
		Canvas.SetLeft(text, 8);
		Canvas.SetTop(text, 124);
		canvas.Children.Add(text);

		return new Border
		{
			Name = "root_border",
			Background = new SolidColorBrush(Argb(0xFFFFFFFF)),
			Child = canvas,
		};
	}
}

using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The <c>transforms-clips</c> golden scene (D-14, plan 03-19, LAYT-06, LAYT-10): rotated and
/// scaled Borders with RenderTransformOrigin (0.5, 0.5), a CompositeTransform with skew, a
/// Border clipped by a RectangleGeometry, a parent with Opacity 0.5 over overlapping children,
/// a FlowDirection RightToLeft StackPanel, a CornerRadius 16 Border whose child overflows the
/// corners, and a Border at fractional offsets (10.4, 7.6) for device-pixel snapping at 150%.
/// </summary>
public sealed class TransformsClipsScene : ElementSceneBase
{
	public override string Name => "transforms-clips";

	public override Size WindowSize => new(260, 180);

	private static SolidColorBrush Brush(uint argb) => new(Color.FromArgb(
		(byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb));

	private static Border Card(string name, double left, double top, double width, double height, uint argb)
	{
		var border = new Border
		{
			Name = name,
			Width = width,
			Height = height,
			Background = Brush(argb),
		};
		Canvas.SetLeft(border, left);
		Canvas.SetTop(border, top);
		return border;
	}

	protected override UIElement Build()
	{
		var canvas = new Canvas { Name = "root" };

		// Elements at fractional offsets exercise device-pixel snapping at 150%.
		canvas.Children.Add(Card("fractional", 10.4, 7.6, 26, 14, 0xFF00897B));

		// Rotated about the center.
		var rotated = Card("rotated", 24, 34, 44, 28, 0xFF1E88E5);
		rotated.RenderTransformOrigin = new Point(0.5, 0.5);
		rotated.RenderTransform = new RotateTransform { Angle = 30 };
		canvas.Children.Add(rotated);

		// Scaled about the center.
		var scaled = Card("scaled", 78, 14, 36, 28, 0xFF43A047);
		scaled.RenderTransformOrigin = new Point(0.5, 0.5);
		scaled.RenderTransform = new ScaleTransform { ScaleX = 1.25, ScaleY = 0.75 };
		canvas.Children.Add(scaled);

		// CompositeTransform with skew, rotation, scale and translate about the center.
		var composite = Card("composite", 132, 14, 40, 30, 0xFFFB8C00);
		composite.RenderTransformOrigin = new Point(0.5, 0.5);
		composite.RenderTransform = new CompositeTransform
		{
			SkewX = 20,
			Rotation = 15,
			ScaleX = 1.1,
			TranslateX = 4,
			TranslateY = -2,
		};
		canvas.Children.Add(composite);

		// A Border clipped by a RectangleGeometry in element space.
		var clipped = Card("clipped", 200, 14, 48, 32, 0xFF8E24AA);
		clipped.Clip = new RectangleGeometry { Rect = new Rect(4, 4, 30, 20) };
		canvas.Children.Add(clipped);

		// A parent at Opacity 0.5 over overlapping opaque children: the subtree is one layer.
		var opacityParent = new Canvas
		{
			Name = "opacity_parent",
			Width = 62,
			Height = 46,
			Opacity = 0.5,
		};
		Canvas.SetLeft(opacityParent, 14);
		Canvas.SetTop(opacityParent, 84);
		opacityParent.Children.Add(Card("opacity_a", 2, 2, 34, 30, 0xFFE53935));
		opacityParent.Children.Add(Card("opacity_b", 20, 10, 34, 30, 0xFF1E88E5));
		canvas.Children.Add(opacityParent);

		// FlowDirection RightToLeft mirrors the StackPanel's subtree about its arrange rect.
		var rtlStack = new StackPanel
		{
			Name = "rtl_stack",
			Orientation = Orientation.Horizontal,
			Spacing = 4,
			FlowDirection = FlowDirection.RightToLeft,
		};
		Canvas.SetLeft(rtlStack, 96);
		Canvas.SetTop(rtlStack, 88);
		rtlStack.Children.Add(new Border { Name = "rtl_red", Width = 18, Height = 16, Background = Brush(0xFFD32F2F) });
		rtlStack.Children.Add(new Border { Name = "rtl_green", Width = 18, Height = 16, Background = Brush(0xFF388E3C) });
		rtlStack.Children.Add(new Border { Name = "rtl_blue", Width = 18, Height = 16, Background = Brush(0xFF1976D2) });
		canvas.Children.Add(rtlStack);

		// CornerRadius 16 clips an overflowing child to the inner rounded rect.
		var rounded = new Border
		{
			Name = "rounded",
			Width = 60,
			Height = 48,
			CornerRadius = new CornerRadius(16),
			Background = Brush(0xFF37474F),
			Child = new Border
			{
				Name = "rounded_child",
				Width = 80,
				Height = 64,
				HorizontalAlignment = HorizontalAlignment.Left,
				VerticalAlignment = VerticalAlignment.Top,
				Background = Brush(0xFFFFC107),
			},
		};
		Canvas.SetLeft(rounded, 176);
		Canvas.SetTop(rounded, 80);
		canvas.Children.Add(rounded);

		return new Border
		{
			Name = "root_border",
			Background = Brush(0xFFFFFFFF),
			Child = canvas,
		};
	}
}

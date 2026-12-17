using System.Reflection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The <c>combined-basic</c> golden scene (plan 03-23, success criterion 3): the C# counterpart of
/// <c>apps/hello/src/scene.rs</c>. A 320x240 white Grid holding a Canvas with a rotated Border with a
/// LinearGradientBrush whose CornerRadius clips an overflowing child, an Ellipse with a
/// RadialGradientBrush stroke, a dashed Path, PNG/JPEG/WebP/GIF Images, a rounded Border with an
/// ImageBrush, a RectangleGeometry-clipped panel at Opacity 0.6, a TextBlock and two Borders sharing
/// one SolidColorBrush. Sources come from the test package (<c>tests/assets/package</c>).
/// </summary>
public sealed class CombinedScene : ElementSceneBase
{
	public override string Name => "combined-basic";

	public override Size WindowSize => new(320, 240);

	private readonly List<Task> _opened = new();

	private static Color Argb(uint argb) => Color.FromArgb(
		(byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);

	private static SolidColorBrush Solid(uint argb) => new(Argb(argb));

	private static T Place<T>(T element, string name, double left, double top) where T : FrameworkElement
	{
		element.Name = name;
		Canvas.SetLeft(element, left);
		Canvas.SetTop(element, top);
		return element;
	}

	private Image ImageOf(string uri, Stretch stretch)
	{
		var image = new Image { Stretch = stretch, Width = 56, Height = 40 };
		var opened = new TaskCompletionSource();
		image.ImageOpened += (_, _) => opened.TrySetResult();
		image.ImageFailed += (_, e) => opened.TrySetException(new InvalidOperationException($"{uri}: {e.ErrorMessage}"));
		_opened.Add(opened.Task);
		image.Source = new BitmapImage(new Uri(uri));
		return image;
	}

	protected override UIElement Build()
	{
		// Register the main window id for the scale-qualifier walk (see ImagesScene).
		var mainId = typeof(Microsoft.UI.Windowing.AppWindow)
			.GetProperty("MainWindowId", BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic)!.GetValue(null)!;
		typeof(Windows.Graphics.Display.DisplayInformation)
			.GetMethod("CreateForWindowIdForTests", BindingFlags.Static | BindingFlags.NonPublic)!
			.Invoke(null, new[] { mainId });

		var canvas = new Canvas { Name = "root" };

		var card = new Border
		{
			Width = 80,
			Height = 50,
			CornerRadius = new CornerRadius(10),
			Background = new LinearGradientBrush
			{
				StartPoint = new Point(0, 0),
				EndPoint = new Point(1, 1),
				GradientStops =
				{
					new GradientStop { Offset = 0, Color = Argb(0xFF1E88E5) },
					new GradientStop { Offset = 1, Color = Argb(0xFF8E24AA) },
				},
			},
			RenderTransformOrigin = new Point(0.5, 0.5),
			RenderTransform = new RotateTransform { Angle = 12 },
			Child = new Border
			{
				Name = "overflow",
				Width = 100,
				Height = 70,
				HorizontalAlignment = HorizontalAlignment.Left,
				VerticalAlignment = VerticalAlignment.Top,
				Background = Solid(0xC0FFC107),
			},
		};
		canvas.Children.Add(Place(card, "gradient_card", 16, 14));

		var radial = new RadialGradientBrush();
		radial.GradientStops.Add(new GradientStop { Offset = 0, Color = Argb(0xFFE53935) });
		radial.GradientStops.Add(new GradientStop { Offset = 1, Color = Argb(0xFF1E88E5) });
		canvas.Children.Add(Place(new Ellipse
		{
			Width = 64,
			Height = 52,
			Fill = Solid(0xFFFFF3E0),
			Stroke = radial,
			StrokeThickness = 6,
		}, "ellipse", 112, 10));

		canvas.Children.Add(Place(new Microsoft.UI.Xaml.Shapes.Path
		{
			Data = (Geometry)"M0,24 L30,0 L60,24 L90,0 L120,24",
			Stroke = Solid(0xFF212121),
			StrokeThickness = 3,
			StrokeDashArray = new DoubleCollection { 3, 2 },
		}, "dashed", 190, 16));

		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/uno-overalls.png", Stretch.Uniform), "png", 8, 80));
		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/Formats/uno-overalls.jpg", Stretch.Uniform), "jpeg", 72, 80));
		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/Formats/uno-overalls.webp", Stretch.Uniform), "webp", 136, 80));
		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/Formats/uno-overalls.gif", Stretch.Uniform), "gif", 200, 80));

		var imageBrush = new ImageBrush
		{
			ImageSource = new BitmapImage(new Uri("ms-appx:///Assets/colored-ellipse.jpg")),
			Stretch = Stretch.UniformToFill,
		};
		var brushOpened = new TaskCompletionSource();
		imageBrush.ImageOpened += (_, _) => brushOpened.TrySetResult();
		imageBrush.ImageFailed += (_, e) => brushOpened.TrySetException(new InvalidOperationException(e.ErrorMessage));
		_opened.Add(brushOpened.Task);
		canvas.Children.Add(Place(new Border
		{
			Width = 48,
			Height = 52,
			CornerRadius = new CornerRadius(6),
			Background = imageBrush,
		}, "brush_border", 264, 74));

		var panel = new Canvas
		{
			Width = 100,
			Height = 64,
			Opacity = 0.6,
			Clip = new RectangleGeometry { Rect = new Rect(6, 6, 84, 48) },
		};
		panel.Children.Add(Place(new Border { Width = 60, Height = 44, Background = Solid(0xFFE53935) }, "panel_red", 0, 0));
		panel.Children.Add(Place(new Border { Width = 60, Height = 44, Background = Solid(0xFF1E88E5) }, "panel_blue", 36, 18));
		canvas.Children.Add(Place(panel, "clipped_panel", 8, 136));

		canvas.Children.Add(Place(new TextBlock
		{
			Text = "Combined scene",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 18,
			Foreground = Solid(0xFF1A1A1A),
		}, "text", 120, 136));

		var shared = Solid(0xFF00897B);
		canvas.Children.Add(Place(new Border { Width = 80, Height = 40, Background = shared }, "shared_a", 120, 176));
		canvas.Children.Add(Place(new Border { Width = 80, Height = 40, Background = shared }, "shared_b", 212, 176));

		return new Grid
		{
			Name = "root_grid",
			Background = Solid(0xFFFFFFFF),
			Children = { canvas },
		};
	}

	protected override Task WhenContentReady(UIElement root) => Task.WhenAll(_opened);
}
